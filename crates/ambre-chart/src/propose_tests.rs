//! The kind proposed for a range, one rule at a time.

use ambre_core::index::{Len, Pos};

use super::{FigureUnit, FirstColumn, RangeShape, propose};
use crate::look::{AxisSide, ChartKind, SeriesShape};

const PLAIN: FigureUnit = FigureUnit::Plain;
const SHARE: FigureUnit = FigureUnit::Percentage;

fn kind(first: FirstColumn, places: u32, series: &[FigureUnit]) -> ChartKind {
    let range = RangeShape {
        first,
        places: Len::new(places),
        series: series.to_vec(),
    };
    propose(&range).kind
}

/// `CHART-042`: dates come first, over every other rule.
#[test]
fn dates_propose_lines() {
    assert_eq!(kind(FirstColumn::Dates, 40, &[PLAIN]), ChartKind::Lines);
    assert_eq!(
        kind(FirstColumn::Dates, 4, &[PLAIN, SHARE]),
        ChartKind::Lines
    );
}

/// `CHART-043`: two columns of numbers are points.
#[test]
fn two_columns_of_numbers_propose_a_scatter() {
    assert_eq!(kind(FirstColumn::Numbers, 40, &[PLAIN]), ChartKind::Scatter);
    assert_ne!(kind(FirstColumn::Texts, 4, &[PLAIN]), ChartKind::Scatter);
    let three = kind(FirstColumn::Numbers, 4, &[PLAIN, PLAIN]);
    assert_ne!(three, ChartKind::Scatter);
}

/// `CHART-044`: one series of percentages among others takes its own axis.
#[test]
fn a_lone_percentage_proposes_a_second_axis() {
    let range = RangeShape {
        first: FirstColumn::Texts,
        places: Len::new(4),
        series: vec![PLAIN, SHARE, PLAIN],
    };
    let proposal = propose(&range);
    assert_eq!(proposal.kind, ChartKind::Combined);
    let (at, look) = proposal.series.expect("a series of its own");
    assert_eq!(at, Pos::new(1));
    assert_eq!(look.side, AxisSide::Second);
    assert_eq!(look.shape, Some(SeriesShape::Line));
    let both = kind(FirstColumn::Texts, 4, &[SHARE, SHARE]);
    assert_eq!(both, ChartKind::Columns);
    assert_eq!(kind(FirstColumn::Texts, 4, &[SHARE]), ChartKind::Columns);
}

/// `CHART-045` and `CHART-046`: twelve labels hold under columns, and more
/// read better beside bars.
#[test]
fn the_number_of_labels_picks_columns_or_bars() {
    assert_eq!(kind(FirstColumn::Texts, 12, &[PLAIN]), ChartKind::Columns);
    assert_eq!(kind(FirstColumn::Texts, 13, &[PLAIN]), ChartKind::Bars);
}
