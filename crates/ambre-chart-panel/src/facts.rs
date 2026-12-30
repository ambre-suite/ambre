//! What the panel shows of the selected chart, and what each press of it asks
//! for (`ambre-spec-charts.md` section 5).

use ambre_chart::{
    AxisLook, AxisRole, AxisSetting, BarGap, ChartChoices, ChartKind, ChartSetting, ChartText,
    Crowding, FileAcross, MarkerDots, SeriesSetting, SeriesShape, SeriesShown, SeriesView,
    Smoothing,
};
use ambre_client_core::NumberForms;
use ambre_commands::{tr, trf};
use ambre_core::id::{Chart, ChartLine, Id};
use ambre_core::index::Pos;
use ambre_core::{Bounded, UnitFraction, Validated};

use crate::names::AxisFormat;

ambre_core::define_flag! {
    /// Whether the labels of a chart are days, which an axis may space truly.
    pub enum DayLabels {
        No,
        Yes,
    }
}

/// The selected chart, as the panel shows it. It holds no drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartFacts {
    pub chart: Id<Chart>,
    pub choices: ChartChoices,
    /// Every series, the hidden ones too.
    pub series: Vec<SeriesView>,
    pub description: String,
    /// What a screen reader hears while the user writes nothing.
    pub built: String,
    pub forms: NumberForms,
    pub currency: &'static str,
    pub days: DayLabels,
    /// What the drawing pools or leaves out at its size.
    pub crowding: Option<Crowding>,
}

/// What a user does to a chart from the panel. Each one is one step of the
/// history.
#[derive(Clone, Debug, PartialEq)]
pub enum ChartAct {
    Set(Vec<ChartSetting>),
    /// The text a screen reader hears. An empty one is none.
    Describe(String),
    /// One setting of each of `series`.
    Series {
        series: Vec<Id<ChartLine>>,
        setting: SeriesSetting,
    },
    /// The order of the series, every one of them named.
    Order(Vec<Id<ChartLine>>),
}

impl ChartFacts {
    /// The series the chart draws, in its order.
    pub fn shown(&self) -> impl Iterator<Item = &SeriesView> {
        self.series
            .iter()
            .filter(|series| series.shown == SeriesShown::Shown)
    }

    /// The series one place up among the ones the chart draws. `None` for
    /// the first one.
    #[must_use]
    pub fn raised(&self, series: &Id<ChartLine>) -> Option<ChartAct> {
        let shown = self.shown().map(|line| &line.id);
        let before = shown.take_while(|id| *id != series).last()?;
        let mut order: Vec<_> = self.series.iter().map(|line| line.id.clone()).collect();
        let from = order.iter().position(|id| id == series)?;
        let line = order.remove(from);
        let to = order.iter().position(|id| id == before)?;
        order.insert(to, line);
        Some(ChartAct::Order(order))
    }

    /// Whether a series may leave: the last one a chart draws stays.
    #[must_use]
    pub fn spares_one(&self) -> bool {
        self.shown().nth(1).is_some()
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

    /// Give each series of the chart `setting`, in one step of the history.
    #[must_use]
    pub fn change_every(&self, setting: SeriesSetting) -> Option<ChartAct> {
        let series: Vec<_> = self.series.iter().map(|line| line.id.clone()).collect();
        (!series.is_empty()).then_some(ChartAct::Series { series, setting })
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
    pub fn set_gap(&self, place: Bounded<UnitFraction>) -> ChartAct {
        let widest = f32::from(Bounded::<BarGap>::MAX.get());
        let percent = (place.get() * widest).round();
        let gap = Bounded::<BarGap>::new(percent as u8).unwrap_or(Bounded::<BarGap>::MAX);
        ChartAct::Set(vec![ChartSetting::Gap(gap)])
    }

    /// Which series a round chart draws, when the chart reads several
    /// (`CHART-064`), and what the drawing pools or leaves out
    /// (`CHART-065`).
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
    pub fn set_format(&self, role: AxisRole, format: AxisFormat) -> ChartAct {
        let code = format.code(self.currency);
        ChartAct::Set(vec![ChartSetting::Axis(role, AxisSetting::Format(code))])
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

/// The unit tests of this module.
#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
