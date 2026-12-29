//! The values a chart reads, and the drawing the view paints.

use ambre_chart::{
    Across, AxisSide, ChartCell, ChartKind, ChartSeries, ChartTable, ChartText, Drawing,
    FigureUnit, FileAcross, FirstColumn, FormatCode, Place, Proposal, RangeShape, propose, reduce,
};
use ambre_core::index::Len;
use ambre_core::{Bounded, Flag as _, Px, Size, Surface, Validated};

use super::lines::{RangeLine, RangeLines, ReadSheet, chart_line, source_of};
use super::record::{ChartRecord, LineRecord};
use crate::logic::document::Uid;
use crate::logic::formula::types::CellValue;
use crate::logic::number_format::{ShownAs, shown_as};
use crate::logic::{Doc, TrameState};
use crate::message::{
    CellFloat, CellFormat, CellPos, CellRect, CellStyle, ChartSource, ChartView, FigureStyles,
    SeriesShown, SeriesView, SourceView,
};

/// The numbers beside the series: the days, or the X of a scatter.
type AcrossValues = Vec<Option<Bounded<CellFloat>>>;

/// The values of a chart as it reads them.
#[derive(Default)]
struct Read {
    /// The cells of each series shown, in the order of the chart.
    cells: Vec<Vec<ChartCell>>,
    /// The first cell of each series that holds a number.
    first: Vec<Option<CellPos>>,
    /// The first cell left out (`CHART-014`).
    unread: Option<CellPos>,
}

impl TrameState {
    /// The chart `record` as the view draws it in `size`.
    pub(super) fn chart_view(&self, record: &ChartRecord, size: Size<Px<Doc>>) -> ChartView {
        let empty = |source| ChartView {
            choices: record.choices.clone(),
            source,
            series: Vec::new(),
            drawing: blank(record, size),
            styles: FigureStyles::default(),
            unread: None,
        };
        let lines = self.sheet_lines();
        let placed = record.range.as_ref().and_then(|range| {
            let id = range.sheet().unwrap_or_else(|| self.active_sheet.clone());
            let index = lines.of(&id, None)?;
            Some((range.place(index)?, id, index))
        });
        let Some((range, id, index)) = placed else {
            return empty(None);
        };
        let source = ChartSource {
            range,
            series_in: record.series_in,
            heads: record.heads,
        };
        let stands = SourceView {
            sheet: id.clone(),
            source: source.clone(),
        };
        let Some(sheet) = ReadSheet::new(self, &id, index) else {
            return empty(None);
        };
        let Some(range) = RangeLines::of(&source, &sheet) else {
            return empty(Some(stands));
        };
        let ordered = ordered(&range.series, &record.order);
        let of = |line: &RangeLine| record.lines.get(&line.uid).copied().unwrap_or_default();
        let shown: Vec<(RangeLine, LineRecord)> = ordered
            .iter()
            .map(|line| (*line, of(line)))
            .filter(|(_, held)| held.shown == SeriesShown::Shown)
            .collect();
        let read = read_cells(&range, &shown, &sheet);
        let label = range.places.first().and_then(|place| range.label(*place));
        let placing = self.placing(record, &range, &sheet);
        let across = match placing {
            FileAcross::Labels => ReadAcross::default(),
            FileAcross::Dates | FileAcross::Numbers => across_values(&range, &sheet),
        };
        let table = ChartTable {
            places: Len::of(range.places.len()),
            across: match placing {
                FileAcross::Labels => Across::Labels,
                FileAcross::Dates => Across::Dates(&across.values),
                FileAcross::Numbers => Across::Numbers(&across.values),
            },
            series: shown
                .iter()
                .zip(&read.cells)
                .map(|((line, held), cells)| ChartSeries {
                    name: range.name(line.slot, &sheet),
                    slot: line.slot,
                    look: held.look,
                    cells,
                    own_across: None,
                })
                .collect(),
        };
        let drawing = reduce(&table, &record.choices.look, drawn_size(size), |place| {
            let at = range.places.get(place.to_usize()).copied();
            at.and_then(|at| range.label(at)).map_or_else(
                || Validated::new(place.next().get().to_string()),
                |at| sheet.text(at),
            )
        });
        let styles = self.figure_styles(record, &shown, &read.first, label, &sheet);
        ChartView {
            choices: record.choices.clone(),
            source: Some(stands),
            series: ordered
                .iter()
                .map(|line| SeriesView {
                    id: chart_line(line.uid),
                    name: range.name(line.slot, &sheet),
                    slot: line.slot,
                    look: of(line).look,
                    shown: of(line).shown,
                })
                .collect(),
            drawing,
            styles,
            unread: read.unread.or(across.unread),
        }
    }

    /// What places the points: the choice of the user, or what the labels
    /// hold. A line over days stands at true intervals (`CHART-019`).
    pub(super) fn placing(
        &self,
        record: &ChartRecord,
        range: &RangeLines,
        sheet: &ReadSheet<'_>,
    ) -> FileAcross {
        let kind = record.choices.look.kind;
        if kind == ChartKind::Scatter {
            return FileAcross::Numbers;
        }
        if !range.heads.places.as_bool() || kind.is_round() {
            return FileAcross::Labels;
        }
        if let Some(chosen) = record.choices.places {
            return match chosen {
                FileAcross::Dates => FileAcross::Dates,
                FileAcross::Labels | FileAcross::Numbers => FileAcross::Labels,
            };
        }
        let first = range.places.first().and_then(|place| range.label(*place));
        let days = matches!(kind, ChartKind::Lines | ChartKind::Area)
            && first.is_some_and(|at| is_day(sheet, at));
        if days {
            FileAcross::Dates
        } else {
            FileAcross::Labels
        }
    }

    /// The formats the figures follow: the code of the user, or the format of
    /// the first number that reads against each axis.
    fn figure_styles(
        &self,
        record: &ChartRecord,
        shown: &[(RangeLine, LineRecord)],
        first: &[Option<CellPos>],
        label: Option<CellPos>,
        sheet: &ReadSheet<'_>,
    ) -> FigureStyles {
        let formats = &record.choices.formats;
        let combined = record.choices.look.kind == ChartKind::Combined;
        let of_axis = |side: AxisSide| {
            shown
                .iter()
                .zip(first)
                .find(|((_, held), at)| {
                    at.is_some()
                        && (if combined {
                            held.look.side
                        } else {
                            AxisSide::Main
                        }) == side
                })
                .and_then(|(_, at)| *at)
        };
        let style = |code: Option<&Validated<FormatCode>>, at: Option<CellPos>| match code {
            Some(code) => CellStyle {
                format: CellFormat::Custom(code.as_str().to_owned()),
                ..CellStyle::default()
            },
            None => at.map(|at| sheet.style(at)).unwrap_or_default(),
        };
        FigureStyles {
            across: style(formats.across.as_ref(), label),
            main: style(formats.main.as_ref(), of_axis(AxisSide::Main)),
            second: style(formats.second.as_ref(), of_axis(AxisSide::Second)),
            forms: self.shown_forms(),
            currency: self.document_locale().currency_symbol(),
        }
    }

    /// The source of a new chart over `range` of the active sheet, and the
    /// chart proposed for it. Reads cells and writes none (`CHART-047`).
    pub(super) fn proposed(&self, range: CellRect) -> Option<(ChartSource, Proposal, Vec<Uid>)> {
        let sheet = ReadSheet::new(self, &self.active_sheet, &self.index)?;
        let source = source_of(range, &sheet);
        let Some(lines) = RangeLines::of(&source, &sheet) else {
            let shape = RangeShape {
                first: FirstColumn::Texts,
                places: Len::ZERO,
                series: Vec::new(),
            };
            return Some((source, propose(&shape), Vec::new()));
        };
        let label = lines.places.first().and_then(|place| lines.label(*place));
        let first = match label.map(|at| (at, sheet.value(at))) {
            Some((at, CellValue::Number(_))) if is_day(&sheet, at) => FirstColumn::Dates,
            Some((_, CellValue::Number(_))) => FirstColumn::Numbers,
            _ => FirstColumn::Texts,
        };
        let units = lines.series.iter().map(|line| {
            let number = lines
                .places
                .iter()
                .map(|place| lines.cell(line.slot, *place))
                .find(|at| matches!(sheet.value(*at), CellValue::Number(_)));
            match number.map(|at| sheet.style(at).format) {
                Some(CellFormat::Percent) => FigureUnit::Percentage,
                Some(CellFormat::Custom(code)) if code.contains('%') => FigureUnit::Percentage,
                _ => FigureUnit::Plain,
            }
        });
        let shape = RangeShape {
            first,
            places: Len::of(lines.places.len()),
            series: units.collect(),
        };
        let uids = lines.series.iter().map(|line| line.uid).collect();
        Some((source, propose(&shape), uids))
    }
}

/// `lines` in the order the user gave, the ones it lacks after them.
pub(super) fn ordered(lines: &[RangeLine], order: &[Uid]) -> Vec<RangeLine> {
    let rank = |line: &RangeLine| {
        order
            .iter()
            .position(|uid| *uid == line.uid)
            .unwrap_or(order.len())
    };
    let mut lines = lines.to_vec();
    lines.sort_by_cached_key(rank);
    lines
}

/// The cells of the series `shown`.
fn read_cells(
    range: &RangeLines,
    shown: &[(RangeLine, LineRecord)],
    sheet: &ReadSheet<'_>,
) -> Read {
    let mut read = Read::default();
    for (line, _) in shown {
        let mut first = None;
        let mut cells = Vec::with_capacity(range.places.len());
        for place in &range.places {
            let at = range.cell(line.slot, *place);
            let cell = match sheet.value(at) {
                CellValue::Empty => ChartCell::Empty,
                value => number(&value).map_or(ChartCell::Unreadable, ChartCell::Number),
            };
            match cell {
                ChartCell::Number(_) => {
                    first.get_or_insert(at);
                }
                ChartCell::Unreadable => {
                    read.unread.get_or_insert(at);
                }
                ChartCell::Empty => {}
            }
            cells.push(cell);
        }
        read.cells.push(cells);
        read.first.push(first);
    }
    read
}

/// What places the points: the labels read as numbers.
#[derive(Default)]
struct ReadAcross {
    values: AcrossValues,
    /// The first label among the numbers that holds none.
    unread: Option<CellPos>,
}

/// The number beside each place when at least half of the filled labels hold
/// one, and else the rank of each place (`CHART-058`).
fn across_values(range: &RangeLines, sheet: &ReadSheet<'_>) -> ReadAcross {
    let mut read = ReadAcross::default();
    let (mut numbers, mut texts) = (0_usize, 0_usize);
    for place in &range.places {
        let at = range.label(*place);
        let value = at.map_or(CellValue::Empty, |at| sheet.value(at));
        let figure = number(&value);
        match (&value, figure) {
            (_, Some(_)) => numbers += 1,
            (CellValue::Empty, None) => {}
            (_, None) => {
                texts += 1;
                read.unread = read.unread.or(at);
            }
        }
        read.values.push(figure);
    }
    if numbers > 0 && numbers >= texts {
        return read;
    }
    ReadAcross {
        values: (1..=range.places.len())
            .map(|rank| Bounded::<CellFloat>::new(f64::from(Len::<Place>::of(rank).get())))
            .collect(),
        unread: None,
    }
}

/// The figure a value is, `None` for a text, an error or an endless number.
fn number(value: &CellValue) -> Option<Bounded<CellFloat>> {
    match value {
        CellValue::Number(number) => Bounded::<CellFloat>::new(*number),
        _ => None,
    }
}

/// Whether `at` shows its number as a date.
fn is_day(sheet: &ReadSheet<'_>, at: CellPos) -> bool {
    matches!(sheet.value(at), CellValue::Number(_))
        && shown_as(&sheet.style(at).format) == ShownAs::Date
}

/// The size the reduction aims at: one pixel of the sheet is one of the
/// screen, whatever the zoom.
fn drawn_size(size: Size<Px<Doc>>) -> Size<Px<Surface>> {
    Size::new(
        Px::<Surface>::new(f64::from(size.width.get())),
        Px::<Surface>::new(f64::from(size.height.get())),
    )
}

/// The frame of a chart with nothing to read.
fn blank(record: &ChartRecord, size: Size<Px<Doc>>) -> Drawing {
    let table = ChartTable {
        places: Len::ZERO,
        across: Across::Labels,
        series: Vec::new(),
    };
    reduce(&table, &record.choices.look, drawn_size(size), |_| {
        Validated::<ChartText>::default()
    })
}
