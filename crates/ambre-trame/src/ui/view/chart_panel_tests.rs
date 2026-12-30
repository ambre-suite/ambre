//! What each control of the panel over a chart asks for, sent to the document
//! and read back as the panel shows it next.

use super::*;
use crate::message::{FloatingBody, SeriesChange, SeriesShown};
use crate::ui::chart_panel::ChartPanel;
use crate::ui::commands as cmd;
use ambre_chart::{
    AxisRole, AxisSetting, BarOrder, ChartKind, ChartSetting, MarkerDots, SeriesSetting, Smoothing,
    Stacking,
};
use ambre_chart_panel::{AxisFormat, ChartAct, written};
use ambre_core::{Bounded, UnitFraction};

impl Wired {
    /// A chart of A1:C3, selected, and what the panel shows of it.
    fn paneled() -> (Self, ChartPanel) {
        let mut wired = Self::filled();
        wired.rig.view.state.select_rect(rect(0, 0, 2, 2));
        wired.rig.view.run_view_command(cmd::INSERT_CHART);
        wired.pump();
        let panel = wired.panel();
        (wired, panel)
    }

    fn panel(&self) -> ChartPanel {
        let object = self.rig.view.object_shown().expect("a chart is selected");
        object.chart().expect("a chart").clone()
    }

    /// Send what a control asked for, and read the panel again.
    fn ask(&mut self, command: Option<TrameCommand>) -> ChartPanel {
        assert!(self.send(command.expect("the control is on")), "it writes");
        self.panel()
    }
}

fn names(panel: &ChartPanel) -> Vec<String> {
    panel
        .facts
        .shown()
        .map(|line| line.name.clone().into_string())
        .collect()
}

/// `TRAME-UI-332`: the panel shows the selected chart, and the cells again
/// once the user leaves it. The bar of a range waits meanwhile.
#[test]
fn the_panel_follows_the_selected_chart() {
    let (mut wired, panel) = Wired::paneled();
    assert_eq!(panel.source.map(|s| s.range), Some(rect(0, 0, 2, 2)));
    let over = |wired: &Wired| wired.rig.view.range_bar_anchor().map(|bar| bar.over);
    assert_ne!(over(&wired), Some(crate::ui::panel::BarOver::Range));
    assert!(wired.rig.key(Key::Escape));
    assert!(wired.rig.view.object_shown().is_none());
    assert_eq!(over(&wired), Some(crate::ui::panel::BarOver::Range));
}

/// `TRAME-UI-332`: the frame publishes the chart once for each change, and
/// not for the frames in between.
#[test]
fn a_frame_with_no_change_publishes_no_chart() {
    use crate::ui::floating::PanelNews;
    let (mut wired, panel) = Wired::paneled();
    let floating = &mut wired.rig.view.state.floating;
    assert_eq!(floating.take_news(), PanelNews::Waiting);
    assert_eq!(floating.take_news(), PanelNews::None);
    wired.ask(Some(
        panel.act(ChartAct::Set(vec![ChartSetting::Kind(ChartKind::Lines)])),
    ));
    let floating = &mut wired.rig.view.state.floating;
    assert_eq!(floating.take_news(), PanelNews::Waiting);
}

/// `TRAME-UI-332`: a setting is written, shown, and set back by the same
/// control.
#[test]
fn each_setting_of_a_chart_goes_and_comes_back() {
    let (mut wired, panel) = Wired::paneled();
    let there = [
        ChartSetting::Kind(ChartKind::Lines),
        ChartSetting::Stacking(Stacking::Stacked),
        ChartSetting::Title(written(" Sales ")),
        ChartSetting::Axis(AxisRole::Main, AxisSetting::Title(written("Units"))),
    ];
    let back = [
        ChartSetting::Kind(panel.facts.choices.look.kind),
        ChartSetting::Stacking(panel.facts.choices.look.stacking),
        ChartSetting::Title(written("  ")),
        ChartSetting::Axis(AxisRole::Main, AxisSetting::Title(None)),
    ];
    let mut now = panel.clone();
    for setting in there {
        now = wired.ask(Some(now.act(ChartAct::Set(vec![setting]))));
    }
    assert_eq!(now.facts.choices.look.kind, ChartKind::Lines);
    assert_eq!(now.facts.choices.look.title, written("Sales"));
    assert_eq!(now.facts.choices.look.main.title, written("Units"));
    for setting in back {
        now = wired.ask(Some(now.act(ChartAct::Set(vec![setting]))));
    }
    assert_eq!(now.facts.choices, panel.facts.choices);
}

/// `TRAME-UI-387`, `CHART-052`: horizontal bars start from the bottom, then
/// from the top again by the same control, and an undo takes back one step.
#[test]
fn the_bars_start_from_the_bottom_and_from_the_top_again() {
    let (mut wired, panel) = Wired::paneled();
    let bars = wired.ask(Some(
        panel.act(ChartAct::Set(vec![ChartSetting::Kind(ChartKind::Bars)])),
    ));
    assert_eq!(bars.facts.choices.look.order, BarOrder::FromTop);
    let order = |order| Some(bars.act(ChartAct::Set(vec![ChartSetting::Order(order)])));
    let turned = wired.ask(order(BarOrder::FromFoot));
    assert_eq!(turned.facts.choices.look.order, BarOrder::FromFoot);
    let undone = wired.ask(Some(TrameCommand::Undo));
    assert_eq!(undone.facts.choices, bars.facts.choices);
    wired.ask(Some(TrameCommand::Redo));
    let back = wired.ask(order(BarOrder::FromTop));
    assert_eq!(back.facts.choices, bars.facts.choices);
}

/// `TRAME-UI-333`: the chart reads the cells the user types, and the lines
/// both ranges hold keep their look.
#[test]
fn a_chart_reads_other_cells_and_keeps_the_look_of_its_series() {
    let (mut wired, panel) = Wired::paneled();
    let panel = wired.ask(panel.over(rect(0, 0, 2, 1)));
    let last = panel.facts.shown().last().expect("a series").id.clone();
    let red = SeriesChange::Look(SeriesSetting::Colour(Some(ambre_core::Rgb::from_bits(
        0xff_0000,
    ))));
    let panel = wired.ask(Some(panel.change(&last, red)));
    let count = panel.facts.shown().count();
    let wider = wired.ask(panel.over(rect(0, 0, 2, 2)));
    assert_eq!(wider.facts.shown().count(), count + 1);
    let kept = wider
        .facts
        .shown()
        .find(|line| line.id == last)
        .expect("kept");
    assert!(kept.look.colour.is_some());
    let narrow = wired.ask(wider.over(rect(0, 0, 2, 1)));
    assert_eq!(narrow.facts.shown().count(), count);
}

/// `TRAME-UI-333`: rows and columns change hands, and come back.
#[test]
fn rows_and_columns_change_hands_and_back() {
    let (mut wired, panel) = Wired::paneled();
    let swapped = wired.ask(panel.swapped());
    assert_ne!(swapped.source, panel.source);
    assert_eq!(wired.ask(swapped.swapped()).source, panel.source);
}

/// `TRAME-UI-333`: a chart keeps its sheet when its cells change from the
/// screen of another sheet's chart.
#[test]
fn a_chart_of_another_sheet_keeps_reading_it() {
    let (mut wired, panel) = Wired::paneled();
    let home = panel.sheet.clone();
    let copied = TrameCommand::Floating {
        sheet_id: home.clone(),
        write: crate::message::FloatingWrite::Duplicate {
            id: panel.id.clone(),
        },
    };
    assert!(wired.send(copied));
    let FloatingBody::Chart(chart) = &wired
        .rig
        .view
        .state
        .floating
        .selected()
        .expect("the copy")
        .body
    else {
        panic!("a chart");
    };
    let read = chart.source.as_ref().map(|source| source.sheet.clone());
    assert_eq!(read, Some(home.clone()));
    let moved = wired.panel().over(rect(0, 0, 2, 3));
    wired.ask(moved);
    let FloatingBody::Chart(chart) = &wired
        .rig
        .view
        .state
        .floating
        .selected()
        .expect("the copy")
        .body
    else {
        panic!("a chart");
    };
    assert_eq!(chart.source.as_ref().map(|s| s.sheet.clone()), Some(home));
}

/// `TRAME-UI-321`: a series goes up, leaves the chart and comes back.
#[test]
fn a_series_goes_up_leaves_and_comes_back() {
    let (mut wired, _) = Wired::paneled();
    // A column of numbers past the range, for the series to add.
    wired.send(TrameCommand::SetCellsBatch {
        cells: (0..3).map(|row| (at(row, 3), "4".to_owned())).collect(),
    });
    let panel = wired.panel();
    let before = names(&panel);
    let last = panel.facts.shown().last().expect("a series").id.clone();
    let first = panel.facts.shown().next().expect("a series").id.clone();
    assert!(
        panel.facts.raised(&first).is_none(),
        "the first one stays first"
    );
    let panel = wired.ask(panel.facts.raised(&last).map(|act| panel.act(act)));
    let mut raised = before.clone();
    let end = raised.len();
    raised.swap(end - 1, end - 2);
    assert_eq!(names(&panel), raised);
    let panel = wired.ask(panel.without(&last));
    assert_eq!(panel.facts.shown().count(), end - 1);
    let hidden = |line: &&crate::message::SeriesView| line.shown == SeriesShown::Hidden;
    assert_eq!(panel.facts.series.iter().filter(hidden).count(), 1);
    let panel = wired.ask(panel.with_one_more());
    assert_eq!(names(&panel), raised, "it comes back where it stood");
    let panel = wired.ask(panel.with_one_more());
    assert_eq!(panel.facts.shown().count(), end + 1, "then the next line");
}

/// `TRAME-UI-321`: the last series of a chart stays.
#[test]
fn the_last_series_of_a_chart_stays() {
    let (mut wired, mut panel) = Wired::paneled();
    loop {
        let first = panel.facts.shown().next().expect("a series").id.clone();
        let Some(command) = panel.without(&first) else {
            break;
        };
        panel = wired.ask(Some(command));
    }
    assert_eq!(panel.facts.shown().count(), 1);
}

/// `TRAME-UI-332`: markers and curves go to each series in one undo step.
#[test]
fn markers_and_curves_go_to_each_series_at_once() {
    let (mut wired, panel) = Wired::paneled();
    let panel = wired.ask(panel.over(rect(0, 0, 2, 3)));
    let plain = panel.clone();
    let dots = SeriesSetting::Markers(match plain.facts.markers() {
        MarkerDots::Shown => MarkerDots::Hidden,
        MarkerDots::Hidden => MarkerDots::Shown,
    });
    let panel = wired.ask(panel.facts.change_every(dots).map(|act| panel.act(act)));
    assert_ne!(panel.facts.markers(), plain.facts.markers());
    let panel = wired.ask(
        panel
            .facts
            .change_every(SeriesSetting::Smoothing(Smoothing::Smooth))
            .map(|act| panel.act(act)),
    );
    assert_eq!(panel.facts.smoothing(), Smoothing::Smooth);
    assert!(wired.send(TrameCommand::Undo));
    let looks = |panel: &ChartPanel| -> Vec<_> {
        panel
            .facts
            .series
            .iter()
            .map(|line| line.look.smoothing)
            .collect()
    };
    assert_eq!(looks(&wired.panel()), looks(&plain), "one step for all");
}

/// `CHART-063`: a format of the panel is stored as its code, and the
/// panel knows it again.
#[test]
fn a_format_of_the_panel_reads_back() {
    let (mut wired, mut panel) = Wired::paneled();
    assert_eq!(
        panel.facts.format(AxisRole::Main),
        Some(AxisFormat::Automatic)
    );
    for format in AxisFormat::ALL.into_iter().rev() {
        panel = wired.ask(Some(
            panel.act(panel.facts.set_format(AxisRole::Main, format)),
        ));
        assert_eq!(panel.facts.format(AxisRole::Main), Some(format));
    }
}

/// `TRAME-UI-332`: the slider of the gap writes a gap the painter takes.
#[test]
fn the_gap_goes_from_none_to_its_most() {
    let (mut wired, mut panel) = Wired::paneled();
    let widest = Bounded::<ambre_chart::BarGap>::MAX.get();
    for (place, gap) in [(1.0, widest), (0.0, 0), (0.5, widest / 2)] {
        let place = Bounded::<UnitFraction>::new(place).expect("a fraction");
        panel = wired.ask(Some(panel.act(panel.facts.set_gap(place))));
        assert_eq!(panel.facts.choices.look.gap.get(), gap);
        let shown = panel.facts.gap_place().expect("a place").get();
        assert!((shown - place.get()).abs() < 0.01, "the thumb stays put");
    }
}

/// `CHART-028`: the words of the user replace the built ones, and an empty
/// text brings them back.
#[test]
fn a_description_replaces_the_built_one() {
    let (mut wired, panel) = Wired::paneled();
    assert!(!panel.facts.built.is_empty());
    let said = wired.ask(Some(panel.act(ChartAct::Describe("Sales fell".to_owned()))));
    assert_eq!(said.facts.description, "Sales fell");
    let again = wired.ask(Some(said.act(ChartAct::Describe(String::new()))));
    assert_eq!(again.facts.description, "");
}

/// `CHART-014`: the panel names the first cell that is a missing point.
#[test]
fn the_panel_names_the_cell_that_holds_no_number() {
    let (mut wired, panel) = Wired::paneled();
    assert_eq!(panel.left_out(), None);
    wired.send(TrameCommand::SetCellsBatch {
        cells: vec![(at(2, 1), "soon".to_owned())],
    });
    let words = wired.panel().left_out().expect("a missing point");
    assert!(words.contains("B3"), "{words}");
}

/// `CHART-064`: over several series, the panel names the one a pie draws,
/// and the rings of a doughnut in their order. Over one, it has no more to say.
#[test]
fn the_panel_names_the_series_of_a_round_chart() {
    let (mut wired, panel) = Wired::paneled();
    assert_eq!(panel.facts.notes(), Vec::<String>::new());
    let kind = |kind| vec![ChartSetting::Kind(kind)];
    let round = wired.ask(Some(panel.act(ChartAct::Set(kind(ChartKind::Doughnut)))));
    let all = names(&round).join(", ");
    assert_eq!(
        round.facts.notes(),
        [format!("One ring per series, from the inside: {all}.")]
    );
    wired.ask(Some(panel.act(ChartAct::Set(kind(ChartKind::Pie)))));
    let mut left = names(&wired.panel());
    while left.len() > 1 {
        let round = wired.panel();
        assert_eq!(
            round.facts.notes(),
            [format!("A pie draws one series: {}.", left[0])]
        );
        let line = round.facts.shown().next().expect("a series").id.clone();
        let out = SeriesChange::Shown(SeriesShown::Hidden);
        wired.ask(Some(round.change(&line, out)));
        left.remove(0);
    }
    assert_eq!(wired.panel().facts.notes(), Vec::<String>::new());
}

/// `CHART-065`: the panel says that slices are pooled, and that bars are
/// left out.
#[test]
fn the_panel_says_what_the_drawing_leaves_out() {
    use ambre_chart::Crowding;
    let (_, mut panel) = Wired::paneled();
    let share = Bounded::new(0.1).expect("a share");
    for (crowding, word) in [
        (Crowding::Bars, "Too many bars"),
        (Crowding::Slices { share }, "Others"),
    ] {
        panel.facts.crowding = Some(crowding);
        assert!(
            panel.facts.notes()[0].contains(word),
            "{:?}",
            panel.facts.notes()
        );
    }
}
