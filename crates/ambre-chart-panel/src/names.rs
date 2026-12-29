//! The choices the lists of the panel offer, by name.

use ambre_chart::{
    AxisSide, BarOrder, ChartKind, EmptyCells, FormatCode, LegendPlace, SeriesShape, Stacking,
    ValueLabels,
};
use ambre_commands::tr;
use ambre_core::Validated;

/// The name of a kind, as the panel lists it.
#[must_use]
pub fn kind_name(kind: ChartKind) -> &'static str {
    match kind {
        ChartKind::Columns => tr!("Columns"),
        ChartKind::Bars => tr!("Bars"),
        ChartKind::Lines => tr!("Lines"),
        ChartKind::Area => tr!("Area"),
        ChartKind::Pie => tr!("Pie"),
        ChartKind::Doughnut => tr!("Doughnut"),
        ChartKind::Scatter => tr!("Scatter"),
        ChartKind::Combined => tr!("Combined"),
    }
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

    /// The code of the format in `currency`, `None` for the one of the cells.
    #[must_use]
    pub(crate) fn code(self, currency: &str) -> Option<Validated<FormatCode>> {
        let code = match self {
            Self::Automatic => return None,
            Self::Grouped => "#,##0".to_owned(),
            Self::Currency => format!("#,##0 \"{currency}\""),
            Self::Percentage => "0%".to_owned(),
        };
        Some(Validated::new(code))
    }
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
