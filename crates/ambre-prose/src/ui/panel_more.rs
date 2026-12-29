//! The settings of a paragraph a writer seldom opens: a fixed line height, what
//! a page break may do, and the tab stops
//! (`features/ambre-spec-prose-toolbar.md section 3`).

use ambre_commands::{Reading, TitleWords, tr, words};
use ambre_core::{FontSize, Mm, PrintLength, Pt};

use crate::message::{
    KeepTogether, KeepWithNext, LineHeight, LineSpacingMultiple, LoneLines, MAX_TAB_STOPS,
    SameStyleGap, SelectionValues, TabAlignment, TabLeader, TabStop,
};
use ambre_client_core::MeasureSystem;

/// One choice of the line spacing list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spacing {
    /// So many times the height of the text.
    Times(LineSpacingMultiple),
    /// The height the field under the list holds, whatever the text.
    Exactly,
    /// That height, or more for a taller text.
    AtLeast,
}

/// The line spacings the paragraph section offers, with their labels.
pub const SPACINGS: [(Spacing, TitleWords); 7] = [
    (Spacing::Times(LineSpacingMultiple::SINGLE), words!("1")),
    (Spacing::Times(LineSpacingMultiple::SEEDED), words!("1.1")),
    (
        Spacing::Times(LineSpacingMultiple::ONE_AND_FIFTEEN),
        words!("1.15"),
    ),
    (
        Spacing::Times(LineSpacingMultiple::ONE_AND_HALF),
        words!("1.5"),
    ),
    (Spacing::Times(LineSpacingMultiple::DOUBLE), words!("2")),
    (Spacing::Exactly, words!("Exactly")),
    (Spacing::AtLeast, words!("At least")),
];

impl Spacing {
    /// The choice `height` reads as.
    #[must_use]
    pub const fn of(height: LineHeight) -> Self {
        match height {
            LineHeight::Multiple(times) => Self::Times(times),
            LineHeight::Exact(_) => Self::Exactly,
            LineHeight::AtLeast(_) => Self::AtLeast,
        }
    }

    /// The line height this choice writes over a text of `size` whose lines
    /// read `shown`. A fixed height starts at the one the lines have, in whole
    /// points, so the text does not jump.
    #[must_use]
    pub fn height(self, shown: LineHeight, size: FontSize) -> LineHeight {
        let points = match shown {
            LineHeight::Exact(points) | LineHeight::AtLeast(points) => points,
            LineHeight::Multiple(times) => {
                // A line of text set solid stands 1.2 times the size of its font.
                PrintLength::<Pt>::new((size.points() * times.get() * 1.2).round())
            }
        };
        match self {
            Self::Times(times) => LineHeight::Multiple(times),
            Self::Exactly => LineHeight::Exact(points),
            Self::AtLeast => LineHeight::AtLeast(points),
        }
    }
}

/// The choices of the line spacing list, with their labels, while the lines
/// read `shown`. A spacing the list does not offer, as a Word file can hold,
/// joins it for as long as it is the one in force.
#[must_use]
pub fn spacing_choices(shown: Option<Spacing>) -> Vec<(Spacing, String)> {
    let mut out: Vec<_> = SPACINGS
        .iter()
        .map(|(spacing, label)| (*spacing, ambre_commands::shown(label).to_owned()))
        .collect();
    if let Some(Spacing::Times(times)) = shown
        && !out.iter().any(|(offered, _)| Some(*offered) == shown)
    {
        let label = (times.get() * 100.0).round() / 100.0;
        out.insert(0, (Spacing::Times(times), label.to_string()));
    }
    out
}

/// `height` with its points set to `points`. A multiple keeps its factor.
#[must_use]
pub const fn with_points(height: LineHeight, points: PrintLength<Pt>) -> LineHeight {
    match height {
        LineHeight::Multiple(_) => height,
        LineHeight::Exact(_) => LineHeight::Exact(points),
        LineHeight::AtLeast(_) => LineHeight::AtLeast(points),
    }
}

/// What the head of the closed fold says it hides: each value that is not the
/// default, and nothing for a plain paragraph (`PROSE-UI-719`).
#[must_use]
pub fn hidden_words(values: &SelectionValues, stops: &[TabStop]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mixed = values.keep_with_next == Reading::Mixed
        || values.keep_together == Reading::Mixed
        || values.lone_lines == Reading::Mixed;
    if mixed {
        out.push(tr!("Mixed page breaks").to_owned());
    }
    if values.keep_with_next == Reading::Uniform(KeepWithNext::WithNext) {
        out.push(tr!("Kept with next").to_owned());
    }
    if values.keep_together == Reading::Uniform(KeepTogether::Together) {
        out.push(tr!("Lines together").to_owned());
    }
    if values.lone_lines == Reading::Uniform(LoneLines::Allowed) {
        out.push(tr!("Lone lines allowed").to_owned());
    }
    if values.same_style_gap == Reading::Uniform(SameStyleGap::Closed) {
        out.push(tr!("Close in the same style").to_owned());
    }
    if !stops.is_empty() {
        out.push(ambre_commands::trn!(
            "{count} tab stop",
            "{count} tab stops",
            stops.len()
        ));
    }
    if values.drop_cap != Reading::Uniform(None) {
        out.push(tr!("Drop cap").to_owned());
    }
    out.join(", ")
}

/// The alignments a tab stop offers, with their labels.
pub const STOP_ALIGNMENTS: [(TabAlignment, TitleWords); 4] = [
    (TabAlignment::Left, words!("Left")),
    (TabAlignment::Center, words!(ctxt = "tab stop", "Centre")),
    (TabAlignment::Right, words!("Right")),
    (TabAlignment::Decimal, words!("Decimal")),
];

/// What a tab stop puts in the gap before it, with its labels.
pub const STOP_LEADERS: [(TabLeader, TitleWords); 4] = [
    (TabLeader::None, words!("None")),
    (TabLeader::Dotted, words!("Dots")),
    (TabLeader::Dashed, words!("Dashes")),
    (TabLeader::Line, words!("Line")),
];

/// One change of a tab stop, as `ProseCommand::SetTabStop` takes it: from
/// `None` it is new, to `None` it goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopEdit {
    /// Where the stop stands now.
    pub from: Option<PrintLength<Pt>>,
    /// The stop in its place.
    pub to: Option<TabStop>,
}

/// The stop that Add a tab stop places: one step past the last one, on the
/// left, with no leader. `None` once a paragraph holds as many as it can.
#[must_use]
pub fn next_stop(stops: &[TabStop], measure: MeasureSystem) -> Option<TabStop> {
    if stops.len() >= MAX_TAB_STOPS {
        return None;
    }
    let step = match measure {
        MeasureSystem::Metric => PrintLength::<Mm>::new(25.0).in_unit::<Pt>(),
        MeasureSystem::UsCustomary => PrintLength::<Pt>::new(72.0),
    };
    let last = stops
        .last()
        .map_or(PrintLength::<Pt>::ZERO, |stop| stop.position);
    Some(TabStop {
        position: last + step,
        alignment: TabAlignment::Left,
        leader: TabLeader::None,
    })
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "panel_more_tests.rs"]
mod tests;
