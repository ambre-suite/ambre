use ambre_chart::{SeriesLook, SeriesSlot};
use ambre_core::Bounded;

use super::*;

/// A chart of `kind` over one series per name.
fn facts(kind: ChartKind, names: &[&str]) -> ChartFacts {
    let mut choices = ChartChoices::default();
    choices.look.kind = kind;
    let line = |(at, name): (usize, &&str)| SeriesView {
        id: Id::from_text(format!("line-{at}")),
        name: Validated::new((*name).to_owned()),
        slot: Pos::<SeriesSlot>::from_usize(at),
        look: SeriesLook::default(),
        shown: SeriesShown::Shown,
    };
    ChartFacts {
        chart: Id::from_text("c1".to_owned()),
        choices,
        series: names.iter().enumerate().map(line).collect(),
        description: String::new(),
        built: String::new(),
        forms: NumberForms::NEUTRAL,
        currency: "$",
        days: DayLabels::No,
        crowding: None,
    }
}

/// `CHART-062`: each kind offers the settings that change its drawing.
#[test]
fn a_kind_offers_no_setting_that_would_change_nothing() {
    for kind in ChartKind::ALL {
        let parts = facts(kind, &["A"]).parts();
        let round = matches!(kind, ChartKind::Pie | ChartKind::Doughnut);
        assert_eq!(parts.has_axes(), !round, "{kind:?}");
        assert_eq!(parts.tints_series(), !round, "{kind:?}");
        assert_eq!(parts.mixes(), kind == ChartKind::Combined);
        assert_eq!(parts.measures_across(), kind == ChartKind::Scatter);
        assert_eq!(parts.orders_bars(), kind == ChartKind::Bars);
        assert!(!(round && (parts.has_bars() || parts.has_lines() || parts.stacks())));
    }
}

/// `CHART-062`: a series goes up one place, and the first one and the last
/// that shows have no such button.
#[test]
fn a_series_goes_up_one_place() {
    let two = facts(ChartKind::Lines, &["A", "B"]);
    let id = |at: usize| two.series[at].id.clone();
    assert_eq!(two.raised(&id(0)), None);
    let order = ChartAct::Order(vec![id(1), id(0)]);
    assert_eq!(two.raised(&id(1)), Some(order));
    assert!(two.spares_one());
    assert!(!facts(ChartKind::Lines, &["A"]).spares_one());
}

/// `CHART-064`: over several series, a pie names the one it draws, and a
/// doughnut its rings in their order. Over one, there is no more to say.
#[test]
fn a_round_chart_names_the_series_it_draws() {
    let said = |kind, names: &[&str]| facts(kind, names).notes();
    assert_eq!(
        said(ChartKind::Pie, &["A", "B"]),
        ["A pie draws one series: A."]
    );
    assert_eq!(
        said(ChartKind::Doughnut, &["A", "B"]),
        ["One ring per series, from the inside: A, B."]
    );
    assert!(said(ChartKind::Pie, &["A"]).is_empty());
    assert!(said(ChartKind::Columns, &["A", "B"]).is_empty());
}

/// `CHART-065`: the panel says that slices are pooled and bars left out.
#[test]
fn the_panel_says_what_the_drawing_leaves_out() {
    let share = Bounded::new(0.1).expect("a share");
    for (crowding, word) in [
        (Crowding::Bars, "Too many bars"),
        (Crowding::Slices { share }, "Others"),
    ] {
        let crowded = ChartFacts {
            crowding: Some(crowding),
            ..facts(ChartKind::Columns, &["A"])
        };
        assert!(crowded.notes()[0].contains(word), "{:?}", crowded.notes());
    }
}
