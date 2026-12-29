//! What the panel shows of the selected chart, and the command each press of
//! it becomes (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_chart_panel::{ChartAct, ChartFacts, DayLabels, built};
use ambre_commands::trf;
use ambre_core::Flag as _;
use ambre_core::id::{ChartLine, Floating, Id, Sheet};

use crate::message::{
    CellFormat, CellPos, CellRect, ChartHeads, ChartSource, FloatingBody, FloatingView,
    FloatingWrite, SeriesChange, SeriesIn, SeriesShown, TrameCommand,
};
use crate::render::ChartFigures;

/// The selected chart, as the panel shows it. It holds no drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartPanel {
    /// What the shared controls read.
    pub facts: ChartFacts,
    pub sheet: Id<Sheet>,
    pub id: Id<Floating>,
    /// `None` once the cells of the chart are gone.
    pub source: Option<ChartSource>,
    /// The first cell whose text or error is a missing point.
    pub unread: Option<CellPos>,
}

impl ChartPanel {
    /// The panel of `view` on `sheet`, `None` for an object that is no chart.
    #[must_use]
    pub fn of(sheet: &Id<Sheet>, view: &FloatingView) -> Option<Self> {
        let FloatingBody::Chart(chart) = &view.body else {
            return None;
        };
        Some(Self {
            facts: ChartFacts {
                chart: Id::from(&view.id),
                choices: chart.choices.clone(),
                series: chart.series.clone(),
                description: view.description.clone(),
                built: built(&chart.drawing, &ChartFigures::new(&chart.styles)),
                forms: chart.styles.forms,
                currency: chart.styles.currency,
                days: DayLabels::from_bool(matches!(chart.styles.across.format, CellFormat::Date)),
                crowding: chart.drawing.crowding,
            },
            sheet: sheet.clone(),
            id: view.id.clone(),
            source: chart.source.as_ref().map(|stands| stands.source.clone()),
            unread: chart.unread,
        })
    }

    fn write(&self, write: FloatingWrite) -> TrameCommand {
        TrameCommand::Floating {
            sheet_id: self.sheet.clone(),
            write,
        }
    }

    /// The command of an act of the shared controls.
    #[must_use]
    pub fn act(&self, act: ChartAct) -> TrameCommand {
        let id = self.id.clone();
        self.write(match act {
            ChartAct::Set(settings) => FloatingWrite::Set { id, settings },
            ChartAct::Describe(text) => FloatingWrite::Describe { id, text },
            ChartAct::Series { series, setting } => match series.as_slice() {
                [one] => return self.change(one, SeriesChange::Look(setting)),
                _ => FloatingWrite::EverySeries {
                    id,
                    series,
                    setting,
                },
            },
            ChartAct::Order(order) => FloatingWrite::Order { id, order },
        })
    }

    pub(super) fn change(&self, series: &Id<ChartLine>, change: SeriesChange) -> TrameCommand {
        self.write(FloatingWrite::Series {
            id: self.id.clone(),
            series: series.clone(),
            change,
        })
    }

    /// The chart over `range`, its lines read as they are today.
    #[must_use]
    pub fn over(&self, range: CellRect) -> Option<TrameCommand> {
        let source = self.source.as_ref()?;
        let source = ChartSource {
            range,
            ..source.clone()
        };
        Some(self.source_write(source))
    }

    fn source_write(&self, source: ChartSource) -> TrameCommand {
        self.write(FloatingWrite::Source {
            id: self.id.clone(),
            source,
        })
    }

    /// The chart with its rows as series and its columns as places, or the
    /// other way. The names change hands with them.
    #[must_use]
    pub fn swapped(&self) -> Option<TrameCommand> {
        let source = self.source.as_ref()?;
        let source = ChartSource {
            range: source.range,
            series_in: match source.series_in {
                SeriesIn::Columns => SeriesIn::Rows,
                SeriesIn::Rows => SeriesIn::Columns,
            },
            heads: ChartHeads {
                series: source.heads.places,
                places: source.heads.series,
            },
        };
        Some(self.source_write(source))
    }

    /// The chart without `series`, which stays in the range. `None` for the
    /// last one a chart draws.
    #[must_use]
    pub fn without(&self, series: &Id<ChartLine>) -> Option<TrameCommand> {
        self.facts
            .spares_one()
            .then(|| self.change(series, SeriesChange::Shown(SeriesShown::Hidden)))
    }

    /// The chart with one series more: the first one the user removed, or the
    /// line past the range. `None` at the end of the sheet.
    #[must_use]
    pub fn with_one_more(&self) -> Option<TrameCommand> {
        let removed = self
            .facts
            .series
            .iter()
            .find(|series| series.shown == SeriesShown::Hidden);
        if let Some(series) = removed {
            return Some(self.change(&series.id, SeriesChange::Shown(SeriesShown::Shown)));
        }
        let source = self.source.as_ref()?;
        let mut last = source.range.bottom_right;
        match source.series_in {
            SeriesIn::Columns if last.col < crate::LAST_COL => last.col = last.col.next(),
            SeriesIn::Rows if last.row < crate::LAST_ROW => last.row = last.row.next(),
            _ => return None,
        }
        self.over(CellRect::spanning(source.range.top_left, last))
    }

    /// What the chart leaves out, for the line under its cells.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        let at = self.unread?;
        let cell = super::data_forms::a1(CellRect::cell(at));
        Some(trf!(
            "{cell} holds no number, so its point is missing.",
            cell = cell
        ))
    }
}
