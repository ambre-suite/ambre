//! The charts and the pictures of a file, into the document and out of it
//! (`1-Foundations/ambre-spec-charts.md` section 3, the files).

use ambre_bus::interop::Outcome;
use ambre_chart::{ChartLoss, FileAcross};
use ambre_core::id::{Floating, Id, Sheet};
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{ContentHash, Point, Size, Validated};
use ambre_xlsx::book::{
    BlockEnd, BookBody, BookChart, BookObject, BookSeries, ChartBlock, SeriesAlong,
};
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::floating::{Corner as FileCorner, Tie};
use ambre_xlsx::report::XlsxConstruct;

use super::lines::{RangeLines, ReadSheet};
use super::place::{sound_inset, sound_size};
use super::record::{
    Body, ChartRecord, Corner, FLOATING_MAX, FloatingRecord, LineRecord, PictureRecord,
};
use super::transfer::slot_of;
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

/// An object of a file, on its way into the document.
pub(in crate::logic) struct ImportedObject {
    pub(in crate::logic) corner: FileCorner,
    pub(in crate::logic) size: Size<Px<Doc>>,
    pub(in crate::logic) tie: Tie,
    pub(in crate::logic) description: String,
    pub(in crate::logic) body: ImportedBody,
}

pub(in crate::logic) enum ImportedBody {
    /// A chart, and the sheet its cells stand on.
    Chart(Id<Sheet>, Box<BookChart>),
    /// A picture, by the address its file is stored under.
    Picture(Validated<ContentHash>),
}

impl ImportedBody {
    const fn construct(&self) -> XlsxConstruct {
        match self {
            Self::Chart(..) => XlsxConstruct::Chart,
            Self::Picture(_) => XlsxConstruct::Picture,
        }
    }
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
    /// Write `objects` over the active sheet, in front of what stands there.
    /// Every sheet of the file stands already, so a chart finds the lines it
    /// reads. `report` counts each one the sheet refused. The caller commits.
    pub(in crate::logic) fn land_objects(
        &mut self,
        objects: Vec<ImportedObject>,
        report: &mut TrameReport,
    ) {
        let room = FLOATING_MAX.saturating_sub(self.floating_records(&self.active_sheet).len());
        let named: Vec<(Option<Uid>, ImportedObject)> = objects
            .into_iter()
            .enumerate()
            .map(|(nth, object)| ((nth < room).then(|| self.mint_uid()).flatten(), object))
            .collect();
        let lines = self.sheet_lines();
        let mut stack = self.stack_end(StackEnd::Front);
        for (uid, object) in named {
            let construct = TrameConstruct::Excel(object.body.construct());
            let landed = uid.is_some_and(|uid| {
                let Some(record) = self.imported(object, stack, &lines) else {
                    return false;
                };
                let id = Id::<Floating>::mint_from(uid.peer, uid.counter);
                let made = self.create_floating(&self.active_sheet, &id, &record);
                made.inspect_err(|e| {
                    tracing::warn!("Trame: an object of the file was refused: {e}");
                })
                .is_ok()
            });
            if landed {
                stack += 1.0;
            } else {
                report.record(construct, Outcome::Dropped);
            }
        }
    }

    /// The record of an object of a file. `None` for one past the grid.
    fn imported(
        &self,
        object: ImportedObject,
        stack: f64,
        lines: &SheetLines<'_>,
    ) -> Option<FloatingRecord> {
        let body = match object.body {
            ImportedBody::Chart(source, chart) => {
                Body::Chart(Box::new(imported_chart(&source, *chart, lines)?))
            }
            ImportedBody::Picture(address) => Body::Picture(PictureRecord {
                address: Some(address),
            }),
        };
        let cell = clipped(CellRange::spanning(object.corner.cell, object.corner.cell))?;
        let place = FloatingPlace {
            cell: cell.top_left,
            inset: object.corner.inset,
            size: object.size,
        };
        Some(FloatingRecord {
            corner: Some(self.corner_of(&place)),
            size: Some(sound_size(Some(object.size))),
            tie: match object.tie {
                Tie::Moves => CornerTie::Moves,
                Tie::MovesAndSizes => CornerTie::MovesAndSizes,
                Tie::Stays => CornerTie::Fixed,
            },
            stack,
            description: object.description,
            body,
        })
    }

    /// The charts and the pictures of `sheet`, laid out by `index`, as a file
    /// takes them. A chart whose range is gone or blank leaves with no series,
    /// and `report` says so. The file of each picture is named in `media`.
    pub(in crate::logic) fn exported_objects(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        lines: &SheetLines<'_>,
        media: &mut IdxVec<ambre_xlsx::picture::MediaSlot, Validated<ContentHash>>,
        report: &mut TrameReport,
    ) -> Vec<BookObject> {
        let mut objects = Vec::new();
        for (_, record) in self.floating_records(sheet) {
            let Some(corner) = file_corner(record.corner.as_ref(), index) else {
                continue;
            };
            let body = match record.body {
                Body::Chart(chart) => {
                    BookBody::Chart(Box::new(self.exported_chart(*chart, sheet, lines, report)))
                }
                Body::Picture(PictureRecord {
                    address: Some(address),
                }) => BookBody::Picture(slot_of(media, &address)),
                // A kind of a later build, which this one cannot write.
                Body::Picture(PictureRecord { address: None }) | Body::Later => {
                    let object = TrameConstruct::Excel(XlsxConstruct::Picture);
                    report.record(object, Outcome::Dropped);
                    continue;
                }
            };
            objects.push(BookObject {
                corner,
                size: sound_size(record.size),
                tie: match record.tie {
                    CornerTie::Moves => Tie::Moves,
                    CornerTie::MovesAndSizes => Tie::MovesAndSizes,
                    CornerTie::Fixed => Tie::Stays,
                },
                description: record.description,
                body,
            });
        }
        objects
    }

    /// `chart` of the sheet `on` as a file takes it.
    fn exported_chart(
        &self,
        chart: ChartRecord,
        on: &Id<Sheet>,
        lines: &SheetLines<'_>,
        report: &mut TrameReport,
    ) -> BookChart {
        let mut choices = chart.choices.clone();
        let (block, series) = match self.exported_block(&chart, on, lines) {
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
        BookChart {
            block,
            series,
            choices,
            solid: chart.solid,
        }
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

/// `chart` of a file, whose cells stand on `source`. `None` for one past the
/// grid.
fn imported_chart(
    source: &Id<Sheet>,
    chart: BookChart,
    lines: &SheetLines<'_>,
) -> Option<ChartRecord> {
    let block = chart.block?;
    let index = lines.of(source, None)?;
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
    Some(ChartRecord {
        range: Some(FollowingRange::on(source, rect, index)),
        series_in,
        heads: ChartHeads {
            series: names_of(block.names),
            places: names_of(block.labels),
        },
        order,
        lines: looks,
        choices: chart.choices,
        solid: chart.solid,
    })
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
