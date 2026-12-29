//! What the panel shows of the selected chart, and the command each press of
//! it becomes (`features/ambre-spec-trame-sheet-charts.md` section 4).

use ambre_chart::{
    AxisLook, AxisRole, AxisSetting, AxisSide, BarGap, BarOrder, ChartChoices, ChartKind,
    ChartSetting, ChartText, Crowding, EmptyCells, FileAcross, FormatCode, LegendPlace, MarkerDots,
    SeriesSetting, SeriesShape, Smoothing, Stacking, ValueLabels,
};
use ambre_client_core::NumberForms;
use ambre_commands::{tr, trf};
use ambre_core::id::{ChartLine, Floating, Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Flag as _, UnitFraction, Validated};

use crate::message::{
    CellFormat, CellPos, CellRect, ChartHeads, ChartSource, FloatingBody, FloatingView,
    FloatingWrite, SeriesChange, SeriesIn, SeriesShown, SeriesView, TrameCommand,
};

ambre_core::define_flag! {
    /// Whether the labels of a chart are days, which an axis may space truly.
    pub enum DayLabels {
        No,
        Yes,
    }
}

/// The selected chart, as the panel shows it. It holds no drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartPanel {
    pub sheet: Id<Sheet>,
    pub id: Id<Floating>,
    pub choices: ChartChoices,
    /// `None` once the cells of the chart are gone.
    pub source: Option<ChartSource>,
    /// Every line of the range, the hidden ones too.
    pub series: Vec<SeriesView>,
    pub description: String,
    /// What a screen reader hears while the user writes nothing.
    pub built: String,
    pub forms: NumberForms,
    pub currency: &'static str,
    pub days: DayLabels,
    /// The first cell whose text or error is a missing point.
    pub unread: Option<CellPos>,
    /// What the drawing pools or leaves out at its size.
    pub crowding: Option<Crowding>,
}

/// The formats the panel offers for the figures of an axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisFormat {
    /// The format of the first cell that reads against the axis.
    Automatic,
    Grouped,
    Currency,
    Percentage,
}

impl AxisFormat {
    pub const ALL: [Self; 4] = [
        Self::Automatic,
        Self::Grouped,
        Self::Currency,
        Self::Percentage,
    ];

    fn code(self, currency: &str) -> Option<Validated<FormatCode>> {
        let code = match self {
            Self::Automatic => return None,
            Self::Grouped => "#,##0".to_owned(),
            Self::Currency => format!("#,##0 \"{currency}\""),
            Self::Percentage => "0%".to_owned(),
        };
        Some(Validated::new(code))
    }
}

impl ChartPanel {
    /// The panel of `view` on `sheet`, `None` for an object that is no chart.
    #[must_use]
    pub fn of(sheet: &Id<Sheet>, view: &FloatingView) -> Option<Self> {
        let FloatingBody::Chart(chart) = &view.body else {
            return None;
        };
        Some(Self {
            sheet: sheet.clone(),
            id: view.id.clone(),
            choices: chart.choices.clone(),
            source: chart.source.as_ref().map(|stands| stands.source.clone()),
            series: chart.series.clone(),
            description: view.description.clone(),
            built: super::floating::built(chart),
            forms: chart.styles.forms,
            currency: chart.styles.currency,
            days: DayLabels::from_bool(matches!(chart.styles.across.format, CellFormat::Date)),
            unread: chart.unread,
            crowding: chart.drawing.crowding,
        })
    }

    fn write(&self, write: FloatingWrite) -> TrameCommand {
        TrameCommand::Floating {
            sheet_id: self.sheet.clone(),
            write,
        }
    }

    /// The command that sets `settings` in one step of the history.
    #[must_use]
    pub fn set(&self, settings: Vec<ChartSetting>) -> TrameCommand {
        self.write(FloatingWrite::Set {
            id: self.id.clone(),
            settings,
        })
    }

    #[must_use]
    pub fn describe(&self, text: &str) -> TrameCommand {
        self.write(FloatingWrite::Describe {
            id: self.id.clone(),
            text: text.trim().to_owned(),
        })
    }

    #[must_use]
    pub fn change(&self, series: &Id<ChartLine>, change: SeriesChange) -> TrameCommand {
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

    /// The series the chart draws, in its order.
    pub fn shown(&self) -> impl Iterator<Item = &SeriesView> {
        self.series
            .iter()
            .filter(|series| series.shown == SeriesShown::Shown)
    }

    /// The series one place up among the ones the chart draws. `None` for
    /// the first one.
    #[must_use]
    pub fn raised(&self, series: &Id<ChartLine>) -> Option<TrameCommand> {
        let shown = self.shown().map(|line| &line.id);
        let before = shown.take_while(|id| *id != series).last()?;
        let mut order: Vec<_> = self.series.iter().map(|line| line.id.clone()).collect();
        let from = order.iter().position(|id| id == series)?;
        let line = order.remove(from);
        let to = order.iter().position(|id| id == before)?;
        order.insert(to, line);
        Some(self.write(FloatingWrite::Order {
            id: self.id.clone(),
            order,
        }))
    }

    /// The chart without `series`, which stays in the range. `None` for the
    /// last one a chart draws.
    #[must_use]
    pub fn without(&self, series: &Id<ChartLine>) -> Option<TrameCommand> {
        self.shown()
            .nth(1)
            .is_some()
            .then(|| self.change(series, SeriesChange::Shown(SeriesShown::Hidden)))
    }

    /// The chart with one series more: the first one the user removed, or the
    /// line past the range. `None` at the end of the sheet.
    #[must_use]
    pub fn with_one_more(&self) -> Option<TrameCommand> {
        let removed = self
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

    /// The shape a combined chart draws `series` with.
    #[must_use]
    pub fn shape(&self, series: &Id<ChartLine>) -> Option<SeriesShape> {
        let at = self.shown().position(|line| line.id == *series)?;
        let looks: Vec<_> = self.shown().map(|line| line.look).collect();
        Some(ambre_chart::shape_of(&looks, Pos::from_usize(at)))
    }

    /// Whether every line of the chart carries dots.
    #[must_use]
    pub fn markers(&self) -> MarkerDots {
        let bare = |line: &SeriesView| line.look.markers == MarkerDots::Hidden;
        if self.shown().all(bare) {
            MarkerDots::Hidden
        } else {
            MarkerDots::Shown
        }
    }

    /// Whether every line of the chart is a curve.
    #[must_use]
    pub fn smoothing(&self) -> Smoothing {
        let curved = |line: &SeriesView| line.look.smoothing == Smoothing::Smooth;
        if self.shown().all(curved) {
            Smoothing::Smooth
        } else {
            Smoothing::Straight
        }
    }

    /// Give each series of the range `setting`, in one step of the history.
    #[must_use]
    pub fn change_every(&self, setting: SeriesSetting) -> Option<TrameCommand> {
        let every: Vec<_> = self.series.iter().map(|line| line.id.clone()).collect();
        (!every.is_empty()).then(|| {
            self.write(FloatingWrite::EverySeries {
                id: self.id.clone(),
                series: every,
                setting,
            })
        })
    }

    #[must_use]
    pub fn axis(&self, role: AxisRole) -> &AxisLook {
        match role {
            AxisRole::Across => &self.choices.look.across,
            AxisRole::Main => &self.choices.look.main,
            AxisRole::Second => &self.choices.look.second,
        }
    }

    /// Where the slider of the gap stands: its end is the widest gap a chart
    /// takes.
    #[must_use]
    pub fn gap_place(&self) -> Option<Bounded<UnitFraction>> {
        let widest = f32::from(Bounded::<BarGap>::MAX.get());
        Bounded::new(f32::from(self.choices.look.gap.get()) / widest)
    }

    /// The gap a slider at `place` asks for.
    #[must_use]
    pub fn set_gap(&self, place: Bounded<UnitFraction>) -> TrameCommand {
        let widest = f32::from(Bounded::<BarGap>::MAX.get());
        let percent = (place.get() * widest).round();
        let gap = Bounded::<BarGap>::new(percent as u8).unwrap_or(Bounded::<BarGap>::MAX);
        self.set(vec![ChartSetting::Gap(gap)])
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

    /// Which series a round chart draws, when the chart reads several
    /// (`TRAME-UI-357`), and what the drawing pools or leaves out
    /// (`TRAME-UI-358`).
    #[must_use]
    pub fn notes(&self) -> Vec<String> {
        let shown: Vec<_> = self.shown().map(|line| line.name.as_str()).collect();
        let round = match (self.choices.look.kind, shown.as_slice()) {
            (ChartKind::Pie, [first, _, ..]) => {
                Some(trf!("A pie draws one series: {series}.", series = first))
            }
            (ChartKind::Doughnut, [_, _, ..]) => Some(trf!(
                "One ring per series, from the inside: {series}.",
                series = shown.join(", ")
            )),
            _ => None,
        };
        let left = match self.crowding {
            Some(Crowding::Bars) => Some(tr!(
                "Too many bars for this width: only the tallest show. Lines show them all."
            )),
            Some(Crowding::Slices { .. }) => {
                Some(tr!("The smallest slices are drawn as one: Others."))
            }
            None => None,
        };
        round.into_iter().chain(left.map(str::to_owned)).collect()
    }

    /// The format of `role`, `None` for a code the panel does not offer.
    #[must_use]
    pub fn format(&self, role: AxisRole) -> Option<AxisFormat> {
        let held = match role {
            AxisRole::Across => &self.choices.formats.across,
            AxisRole::Main => &self.choices.formats.main,
            AxisRole::Second => &self.choices.formats.second,
        };
        AxisFormat::ALL
            .into_iter()
            .find(|format| format.code(self.currency) == *held)
    }

    #[must_use]
    pub fn set_format(&self, role: AxisRole, format: AxisFormat) -> TrameCommand {
        let code = format.code(self.currency);
        self.set(vec![ChartSetting::Axis(role, AxisSetting::Format(code))])
    }

    /// How the days stand, [`FileAcross::Dates`] at their true intervals.
    /// `None` when no axis of the chart may space them.
    #[must_use]
    pub fn day_places(&self) -> Option<FileAcross> {
        let kind = self.choices.look.kind;
        let spaces = !kind.is_round() && kind != ChartKind::Scatter;
        let own = match kind {
            ChartKind::Lines | ChartKind::Area => FileAcross::Dates,
            _ => FileAcross::Labels,
        };
        let places = self.choices.places.unwrap_or(own);
        (spaces && self.days == DayLabels::Yes).then_some(places)
    }

    /// The parts the kind of the chart leaves the user to set.
    #[must_use]
    pub fn parts(&self) -> ChartParts {
        ChartParts::of(self.choices.look.kind)
    }
}

/// What the panel offers for one kind of chart. A control that would change
/// nothing on the drawing does not show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChartParts(ChartKind);

impl ChartParts {
    #[must_use]
    pub const fn of(kind: ChartKind) -> Self {
        Self(kind)
    }

    #[must_use]
    pub const fn stacks(self) -> bool {
        self.0.stacks()
    }

    #[must_use]
    pub const fn has_axes(self) -> bool {
        !self.0.is_round()
    }

    #[must_use]
    pub const fn has_bars(self) -> bool {
        matches!(
            self.0,
            ChartKind::Columns | ChartKind::Bars | ChartKind::Combined
        )
    }

    /// The bars lie down, so they start from the top or from the bottom.
    #[must_use]
    pub const fn orders_bars(self) -> bool {
        matches!(self.0, ChartKind::Bars)
    }

    #[must_use]
    pub const fn has_lines(self) -> bool {
        matches!(
            self.0,
            ChartKind::Lines | ChartKind::Area | ChartKind::Combined
        )
    }

    /// Each series picks its shape and its axis.
    #[must_use]
    pub const fn mixes(self) -> bool {
        matches!(self.0, ChartKind::Combined)
    }

    /// Each series takes one colour. A pie colours its slices instead.
    #[must_use]
    pub const fn tints_series(self) -> bool {
        !self.0.is_round()
    }

    /// The numbers stand on both axes.
    #[must_use]
    pub const fn measures_across(self) -> bool {
        matches!(self.0, ChartKind::Scatter)
    }
}

/// The text of a field as a setting stores it: none when blank.
#[must_use]
pub fn written(text: &str) -> Option<Validated<ChartText>> {
    let text = text.trim();
    (!text.is_empty()).then(|| Validated::new(text.to_owned()))
}

/// The name of a choice in a list of the panel.
pub trait Named: Copy + PartialEq + Sized + 'static {
    const ALL: &'static [Self];

    fn name(self) -> &'static str;
}

impl Named for Stacking {
    const ALL: &'static [Self] = &[Self::Apart, Self::Stacked, Self::Full];

    fn name(self) -> &'static str {
        match self {
            Self::Apart => tr!("Apart"),
            Self::Stacked => tr!("Stacked"),
            Self::Full => "100%",
        }
    }
}

impl Named for LegendPlace {
    const ALL: &'static [Self] = &[Self::Hidden, Self::Below, Self::Right];

    fn name(self) -> &'static str {
        match self {
            Self::Hidden => tr!("None"),
            Self::Below => tr!("Below"),
            Self::Right => tr!("Right"),
        }
    }
}

impl Named for BarOrder {
    const ALL: &'static [Self] = &[Self::FromTop, Self::FromFoot];

    fn name(self) -> &'static str {
        match self {
            Self::FromTop => tr!("Top"),
            Self::FromFoot => tr!("Bottom"),
        }
    }
}

impl Named for ValueLabels {
    const ALL: &'static [Self] = &[Self::Hidden, Self::Value, Self::Percentage];

    fn name(self) -> &'static str {
        match self {
            Self::Hidden => tr!("None"),
            Self::Value => tr!("Value"),
            Self::Percentage => tr!("Percent"),
        }
    }
}

impl Named for EmptyCells {
    const ALL: &'static [Self] = &[Self::Gap, Self::Zero, Self::Joined];

    fn name(self) -> &'static str {
        match self {
            Self::Gap => tr!("Gap"),
            Self::Zero => tr!("Zero"),
            Self::Joined => tr!("Joined"),
        }
    }
}

impl Named for SeriesShape {
    const ALL: &'static [Self] = &[Self::Columns, Self::Line, Self::Area];

    fn name(self) -> &'static str {
        match self {
            Self::Columns => tr!("Columns"),
            Self::Line => tr!("Line"),
            Self::Area => tr!("Area"),
        }
    }
}

impl Named for AxisSide {
    const ALL: &'static [Self] = &[Self::Main, Self::Second];

    fn name(self) -> &'static str {
        match self {
            Self::Main => tr!("Main axis"),
            Self::Second => tr!("Second axis"),
        }
    }
}

impl Named for AxisFormat {
    const ALL: &'static [Self] = &Self::ALL;

    fn name(self) -> &'static str {
        match self {
            Self::Automatic => tr!("As the cells"),
            Self::Grouped => tr!("Number"),
            Self::Currency => tr!("Currency"),
            Self::Percentage => tr!("Percent"),
        }
    }
}
