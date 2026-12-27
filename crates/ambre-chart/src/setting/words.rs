//! The words a document stores for each choice. A word never changes once a
//! build wrote it.

use super::Stored;
use crate::file::FileAcross;
use crate::look::{
    AxisSide, BarOrder, ChartKind, EmptyCells, GridLines, LegendPlace, MarkerDots, SeriesShape,
    Smoothing, Stacking, ValueLabels,
};

/// A closed choice, stored as one word.
pub(super) trait Word: Copy + Sized + 'static {
    const WORDS: &'static [(Self, &'static str)];

    /// The value a document holds for this choice.
    fn stored(self) -> Stored;

    /// The choice `stored` spells.
    fn read(stored: &Stored) -> Option<Self> {
        let Stored::Text(text) = stored else {
            return None;
        };
        let mut words = Self::WORDS.iter();
        words.find(|(_, word)| word == text).map(|(of, _)| *of)
    }
}

/// The words of one choice. The `match` makes a variant with no word fail to
/// compile.
macro_rules! words {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        impl Word for $name {
            const WORDS: &'static [(Self, &'static str)] = &[$((Self::$variant, $word)),+];

            fn stored(self) -> Stored {
                Stored::Text(match self { $(Self::$variant => $word),+ }.to_owned())
            }
        }
    };
}

words!(ChartKind {
    Columns = "columns",
    Bars = "bars",
    Lines = "lines",
    Area = "area",
    Pie = "pie",
    Doughnut = "doughnut",
    Scatter = "scatter",
    Combined = "combined",
});
words!(Stacking {
    Apart = "apart",
    Stacked = "stacked",
    Full = "full",
});
words!(LegendPlace {
    Hidden = "hidden",
    Below = "below",
    Right = "right",
});
words!(ValueLabels {
    Hidden = "hidden",
    Value = "value",
    Percentage = "percentage",
});
words!(EmptyCells {
    Gap = "gap",
    Zero = "zero",
    Joined = "joined",
});
words!(GridLines {
    Shown = "shown",
    Hidden = "hidden",
});
words!(MarkerDots {
    Shown = "shown",
    Hidden = "hidden",
});
words!(Smoothing {
    Straight = "straight",
    Smooth = "smooth",
});
words!(AxisSide {
    Main = "main",
    Second = "second",
});
words!(SeriesShape {
    Columns = "columns",
    Line = "line",
    Area = "area",
});
words!(BarOrder {
    FromTop = "top",
    FromFoot = "foot",
});
words!(FileAcross {
    Labels = "labels",
    Dates = "dates",
    Numbers = "numbers",
});
