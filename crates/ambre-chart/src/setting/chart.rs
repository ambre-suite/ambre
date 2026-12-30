//! The settings of the whole chart.

use ambre_client_core::CellFloat;
use ambre_core::crdt::CrdtName as _;
use ambre_core::{Bounded, Validated};
use serde::{Deserialize, Serialize};

use super::Stored;
use super::words::Word;
use crate::file::{AxisFormats, FileAcross, FormatCode};
use crate::look::{
    AxisLook, BarGap, BarOrder, ChartKind, ChartLook, ChartText, EmptyCells, GridLines,
    LegendPlace, Stacking, ValueLabels,
};

ambre_core::crdt_names! {
    /// The keys of a chart, the same in a sheet and on a board.
    pub enum ChartKey: FieldKey {
        Kind = "chart_kind",
        Stacking = "stacking",
        Title = "title",
        Legend = "legend",
        Labels = "labels",
        Empty = "empty",
        Gap = "gap",
        Order = "order",
        /// What places the points from left to right. Absent is automatic.
        Places = "places",
        AcrossTitle = "across_title",
        AcrossLowest = "across_lowest",
        AcrossHighest = "across_highest",
        AcrossStep = "across_step",
        AcrossFormat = "across_format",
        AcrossGrid = "across_grid",
        MainTitle = "main_title",
        MainLowest = "main_lowest",
        MainHighest = "main_highest",
        MainStep = "main_step",
        MainFormat = "main_format",
        MainGrid = "main_grid",
        SecondTitle = "second_title",
        SecondLowest = "second_lowest",
        SecondHighest = "second_highest",
        SecondStep = "second_step",
        SecondFormat = "second_format",
        SecondGrid = "second_grid",
    }
}

/// An axis of a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AxisRole {
    /// The labels, or the X of a scatter.
    Across,
    Main,
    Second,
}

/// One setting of an axis. `None` is the automatic choice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum AxisSetting {
    Title(Option<Validated<ChartText>>),
    Lowest(Option<Bounded<CellFloat>>),
    Highest(Option<Bounded<CellFloat>>),
    Step(Option<Bounded<CellFloat>>),
    Format(Option<Validated<FormatCode>>),
    Grid(GridLines),
}

/// One setting of a chart, with the value the user gives it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ChartSetting {
    Kind(ChartKind),
    Stacking(Stacking),
    Title(Option<Validated<ChartText>>),
    Legend(LegendPlace),
    Labels(Option<ValueLabels>),
    Empty(EmptyCells),
    Gap(Bounded<BarGap>),
    Order(BarOrder),
    Places(Option<FileAcross>),
    Axis(AxisRole, AxisSetting),
}

/// Every choice of the user on a chart, its series aside.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChartChoices {
    pub look: ChartLook,
    pub formats: AxisFormats,
    /// `None` lets the labels decide.
    pub places: Option<FileAcross>,
}

impl ChartChoices {
    /// The choices a document holds, `stored` answering what stands under a
    /// key. A value no build writes reads as the default of its key.
    #[must_use]
    pub fn read(stored: impl Fn(ChartKey) -> Option<Stored>) -> Self {
        let mut choices = Self::default();
        for key in ChartKey::ALL {
            let held = stored(*key).and_then(|held| ChartSetting::read(*key, &held));
            if let Some(setting) = held {
                setting.apply(&mut choices);
            }
        }
        choices
    }

    const fn axis(&self, role: AxisRole) -> (&AxisLook, Option<&Validated<FormatCode>>) {
        match role {
            AxisRole::Across => (&self.look.across, self.formats.across.as_ref()),
            AxisRole::Main => (&self.look.main, self.formats.main.as_ref()),
            AxisRole::Second => (&self.look.second, self.formats.second.as_ref()),
        }
    }

    const fn axis_mut(
        &mut self,
        role: AxisRole,
    ) -> (&mut AxisLook, &mut Option<Validated<FormatCode>>) {
        match role {
            AxisRole::Across => (&mut self.look.across, &mut self.formats.across),
            AxisRole::Main => (&mut self.look.main, &mut self.formats.main),
            AxisRole::Second => (&mut self.look.second, &mut self.formats.second),
        }
    }
}

impl AxisSetting {
    const fn key(&self, role: AxisRole) -> ChartKey {
        use AxisRole::{Across, Main, Second};
        match (role, self) {
            (Across, Self::Title(_)) => ChartKey::AcrossTitle,
            (Across, Self::Lowest(_)) => ChartKey::AcrossLowest,
            (Across, Self::Highest(_)) => ChartKey::AcrossHighest,
            (Across, Self::Step(_)) => ChartKey::AcrossStep,
            (Across, Self::Format(_)) => ChartKey::AcrossFormat,
            (Across, Self::Grid(_)) => ChartKey::AcrossGrid,
            (Main, Self::Title(_)) => ChartKey::MainTitle,
            (Main, Self::Lowest(_)) => ChartKey::MainLowest,
            (Main, Self::Highest(_)) => ChartKey::MainHighest,
            (Main, Self::Step(_)) => ChartKey::MainStep,
            (Main, Self::Format(_)) => ChartKey::MainFormat,
            (Main, Self::Grid(_)) => ChartKey::MainGrid,
            (Second, Self::Title(_)) => ChartKey::SecondTitle,
            (Second, Self::Lowest(_)) => ChartKey::SecondLowest,
            (Second, Self::Highest(_)) => ChartKey::SecondHighest,
            (Second, Self::Step(_)) => ChartKey::SecondStep,
            (Second, Self::Format(_)) => ChartKey::SecondFormat,
            (Second, Self::Grid(_)) => ChartKey::SecondGrid,
        }
    }

    fn stored(&self) -> Option<Stored> {
        match self {
            Self::Title(title) => words(title.as_ref()),
            Self::Lowest(value) | Self::Highest(value) | Self::Step(value) => {
                value.map(|value| Stored::Number(value.get()))
            }
            Self::Format(format) => words(format.as_ref()),
            Self::Grid(grid) => unless_default(*grid),
        }
    }

    fn apply(self, axis: &mut AxisLook, held: &mut Option<Validated<FormatCode>>) {
        match self {
            Self::Title(title) => axis.title = title,
            Self::Lowest(value) => axis.lowest = value,
            Self::Highest(value) => axis.highest = value,
            Self::Step(value) => axis.step = value,
            Self::Format(format) => *held = format,
            Self::Grid(grid) => axis.grid = grid,
        }
    }
}

impl ChartSetting {
    #[must_use]
    pub const fn key(&self) -> ChartKey {
        match self {
            Self::Kind(_) => ChartKey::Kind,
            Self::Stacking(_) => ChartKey::Stacking,
            Self::Title(_) => ChartKey::Title,
            Self::Legend(_) => ChartKey::Legend,
            Self::Labels(_) => ChartKey::Labels,
            Self::Empty(_) => ChartKey::Empty,
            Self::Gap(_) => ChartKey::Gap,
            Self::Order(_) => ChartKey::Order,
            Self::Places(_) => ChartKey::Places,
            Self::Axis(role, setting) => setting.key(*role),
        }
    }

    /// What the document holds for it, `None` for the default.
    #[must_use]
    pub fn stored(&self) -> Option<Stored> {
        match self {
            Self::Kind(kind) => unless_default(*kind),
            Self::Stacking(stacking) => unless_default(*stacking),
            Self::Title(title) => words(title.as_ref()),
            Self::Legend(place) => unless_default(*place),
            Self::Labels(labels) => labels.map(Word::stored),
            Self::Empty(empty) => unless_default(*empty),
            Self::Gap(gap) => {
                (*gap != Bounded::default()).then(|| Stored::Number(f64::from(gap.get())))
            }
            Self::Order(order) => unless_default(*order),
            Self::Places(places) => places.map(Word::stored),
            Self::Axis(_, setting) => setting.stored(),
        }
    }

    /// The setting a document holds under `key`, `None` for a value no build
    /// writes.
    #[must_use]
    pub fn read(key: ChartKey, stored: &Stored) -> Option<Self> {
        use AxisRole::{Across, Main, Second};
        Some(match key {
            ChartKey::Kind => Self::Kind(Word::read(stored)?),
            ChartKey::Stacking => Self::Stacking(Word::read(stored)?),
            ChartKey::Title => Self::Title(Some(stored.words()?)),
            ChartKey::Legend => Self::Legend(Word::read(stored)?),
            ChartKey::Labels => Self::Labels(Some(Word::read(stored)?)),
            ChartKey::Empty => Self::Empty(Word::read(stored)?),
            ChartKey::Gap => {
                let share = u8::try_from(stored.whole()?).ok()?;
                Self::Gap(Bounded::new(share)?)
            }
            ChartKey::Order => Self::Order(Word::read(stored)?),
            ChartKey::Places => Self::Places(Some(Word::read(stored)?)),
            ChartKey::AcrossTitle => Self::Axis(Across, AxisSetting::Title(Some(stored.words()?))),
            ChartKey::AcrossLowest => {
                Self::Axis(Across, AxisSetting::Lowest(Some(stored.number()?)))
            }
            ChartKey::AcrossHighest => {
                Self::Axis(Across, AxisSetting::Highest(Some(stored.number()?)))
            }
            ChartKey::AcrossStep => Self::Axis(Across, AxisSetting::Step(Some(stored.number()?))),
            ChartKey::AcrossFormat => {
                Self::Axis(Across, AxisSetting::Format(Some(stored.words()?)))
            }
            ChartKey::AcrossGrid => Self::Axis(Across, AxisSetting::Grid(Word::read(stored)?)),
            ChartKey::MainTitle => Self::Axis(Main, AxisSetting::Title(Some(stored.words()?))),
            ChartKey::MainLowest => Self::Axis(Main, AxisSetting::Lowest(Some(stored.number()?))),
            ChartKey::MainHighest => Self::Axis(Main, AxisSetting::Highest(Some(stored.number()?))),
            ChartKey::MainStep => Self::Axis(Main, AxisSetting::Step(Some(stored.number()?))),
            ChartKey::MainFormat => Self::Axis(Main, AxisSetting::Format(Some(stored.words()?))),
            ChartKey::MainGrid => Self::Axis(Main, AxisSetting::Grid(Word::read(stored)?)),
            ChartKey::SecondTitle => Self::Axis(Second, AxisSetting::Title(Some(stored.words()?))),
            ChartKey::SecondLowest => {
                Self::Axis(Second, AxisSetting::Lowest(Some(stored.number()?)))
            }
            ChartKey::SecondHighest => {
                Self::Axis(Second, AxisSetting::Highest(Some(stored.number()?)))
            }
            ChartKey::SecondStep => Self::Axis(Second, AxisSetting::Step(Some(stored.number()?))),
            ChartKey::SecondFormat => {
                Self::Axis(Second, AxisSetting::Format(Some(stored.words()?)))
            }
            ChartKey::SecondGrid => Self::Axis(Second, AxisSetting::Grid(Word::read(stored)?)),
        })
    }

    pub fn apply(self, choices: &mut ChartChoices) {
        let look = &mut choices.look;
        match self {
            Self::Kind(kind) => look.kind = kind,
            Self::Stacking(stacking) => look.stacking = stacking,
            Self::Title(title) => look.title = title,
            Self::Legend(place) => look.legend = place,
            Self::Labels(labels) => look.labels = labels,
            Self::Empty(empty) => look.empty = empty,
            Self::Gap(gap) => look.gap = gap,
            Self::Order(order) => look.order = order,
            Self::Places(places) => choices.places = places,
            Self::Axis(role, setting) => {
                let (axis, format) = choices.axis_mut(role);
                setting.apply(axis, format);
            }
        }
    }

    /// Every setting of `choices`.
    #[must_use]
    pub fn all(choices: &ChartChoices) -> Vec<Self> {
        let look = &choices.look;
        let mut all = vec![
            Self::Kind(look.kind),
            Self::Stacking(look.stacking),
            Self::Title(look.title.clone()),
            Self::Legend(look.legend),
            Self::Labels(look.labels),
            Self::Empty(look.empty),
            Self::Gap(look.gap),
            Self::Order(look.order),
            Self::Places(choices.places),
        ];
        for role in [AxisRole::Across, AxisRole::Main, AxisRole::Second] {
            let (axis, format) = choices.axis(role);
            let settings = [
                AxisSetting::Title(axis.title.clone()),
                AxisSetting::Lowest(axis.lowest),
                AxisSetting::Highest(axis.highest),
                AxisSetting::Step(axis.step),
                AxisSetting::Format(format.cloned()),
                AxisSetting::Grid(axis.grid),
            ];
            all.extend(settings.map(|setting| Self::Axis(role, setting)));
        }
        all
    }
}

/// The word of a choice, `None` for its default.
fn unless_default<W: Word + Default + PartialEq>(choice: W) -> Option<Stored> {
    (choice != W::default()).then(|| choice.stored())
}

/// A text a person wrote. An empty one stores nothing.
fn words<V: ambre_core::Free>(text: Option<&Validated<V>>) -> Option<Stored> {
    let text = text?.as_str();
    (!text.is_empty()).then(|| Stored::Text(text.to_owned()))
}
