//! The objects of a sheet, from the command to the document and back.

use ambre_chart::{
    AxisRole, AxisSetting, AxisSide, BarGap, BarOrder, ChartChoices, ChartKind, ChartSetting,
    EmptyCells, FileAcross, GridLines, LegendPlace, MarkerDots, SeriesSetting, SeriesShape,
    Smoothing, Stacking, ValueLabels,
};
use ambre_core::id::{ChartLine, Floating, Id};
use ambre_core::index::Pos;
use ambre_core::{Bounded, PeerId, Point, Rgb, Size, Validated};

use super::record::{Body, ChartRecord, FloatingRecord, LineRecord};
use crate::logic::following::FollowingRange;
use crate::logic::test_support::{at, rect};
use crate::logic::{Doc, Px, SheetRoot, TrameOutcome, TrameState};
use crate::message::{
    CellRect, ChartHeads, ChartSource, ChartView, CornerTie, FloatingBody, FloatingPlace,
    FloatingSheet, FloatingView, FloatingWrite, LineNames, SeriesChange, SeriesIn, SeriesShown,
    StackEnd,
};
use crate::{Row, TrameCommand, TrameEvent};

fn place(row: u32, col: u32) -> FloatingPlace {
    FloatingPlace {
        cell: at(row, col),
        inset: Point::new(Px::<Doc>::new(5.0), Px::<Doc>::new(3.0)),
        size: Size::new(Px::<Doc>::new(400.0), Px::<Doc>::new(270.0)),
    }
}

/// Four months of two series, under their names.
const SALES: [[&str; 3]; 5] = [
    ["Month", "North", "South"],
    ["Jan", "10", "4"],
    ["Feb", "20", "5"],
    ["Mar", "30", "6"],
    ["Apr", "40", "7"],
];

fn fill(state: &mut TrameState, rows: &[[&str; 3]]) {
    for (row, cells) in rows.iter().enumerate() {
        for (col, text) in cells.iter().enumerate() {
            state.enter_text(
                Pos::from_usize(row),
                Pos::from_usize(col),
                (*text).to_owned(),
            );
        }
    }
}

pub(in crate::logic) fn sales(peer: u64) -> TrameState {
    let mut state = TrameState::with_peer(PeerId::new(peer));
    fill(&mut state, &SALES);
    state
}

pub(in crate::logic) fn write(state: &mut TrameState, write: FloatingWrite) -> TrameOutcome {
    let sheet_id = state.active_sheet.clone();
    state.handle_command(TrameCommand::Floating { sheet_id, write })
}

/// What `outcome` says of the objects.
fn told(outcome: &TrameOutcome) -> Option<&FloatingSheet> {
    outcome.display.iter().find_map(|event| match event {
        TrameEvent::Floating(sheet) => Some(&**sheet),
        _ => None,
    })
}

pub(in crate::logic) fn add(state: &mut TrameState, range: CellRect) -> Id<Floating> {
    let outcome = write(
        state,
        FloatingWrite::AddChart {
            range,
            place: place(7, 1),
        },
    );
    let sheet = told(&outcome).expect("the view hears of the chart");
    sheet.made.clone().expect("the answer names the new chart")
}

/// The objects as the view would hold them, read again from the document.
pub(in crate::logic) fn views(state: &mut TrameState) -> Vec<FloatingView> {
    state.floating = super::ToldFloating::default();
    let mut display = Vec::new();
    state.tell_floating(&mut display);
    match display.pop() {
        Some(TrameEvent::Floating(sheet)) => sheet.changed,
        _ => Vec::new(),
    }
}

fn chart(state: &mut TrameState) -> ChartView {
    match views(state).pop().expect("one object").body {
        FloatingBody::Chart(chart) => *chart,
        FloatingBody::Picture(_) | FloatingBody::Later => panic!("a chart"),
    }
}

/// The values the chart draws, series by series.
fn values(chart: &ChartView) -> Vec<Vec<f64>> {
    let of = |series: &ambre_chart::DrawnSeries| {
        let marks = series.runs.iter().flatten();
        marks.map(|mark| mark.value.get()).collect()
    };
    chart.drawing.series.iter().map(of).collect()
}

/// The name and the values of each series the one chart of the sheet draws.
#[cfg(not(target_arch = "wasm32"))]
pub(in crate::logic) fn chart_values(state: &mut TrameState) -> Vec<(String, Vec<f64>)> {
    let chart = chart(state);
    let names = names(&chart).into_iter().map(str::to_owned);
    names.zip(values(&chart)).collect()
}

fn range(chart: &ChartView) -> Option<CellRect> {
    chart.source.as_ref().map(|held| held.source.range)
}

fn names(chart: &ChartView) -> Vec<&str> {
    chart.series.iter().map(|one| one.name.as_str()).collect()
}

fn line(chart: &ChartView, at: usize) -> Id<ChartLine> {
    chart.series[at].id.clone()
}

fn select(state: &mut TrameState, block: CellRect) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: block.bottom_right.row,
        col: block.bottom_right.col,
        corner_row: block.top_left.row,
        corner_col: block.top_left.col,
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

/// `CHART-002`, `CHART-047`: the chart draws the cells of its range, stores
/// the range alone, and writes no cell.
#[test]
fn a_chart_stores_its_range_and_no_value() {
    let mut state = sales(1);
    let cells = state
        .sheet_map(SheetRoot::Cells, &state.active_sheet)
        .get_deep_value();
    add(&mut state, rect(0, 0, 4, 2));
    let shown = chart(&mut state);
    assert_eq!(names(&shown), ["North", "South"]);
    assert_eq!(
        values(&shown),
        [vec![10.0, 20.0, 30.0, 40.0], vec![4.0, 5.0, 6.0, 7.0]]
    );
    let labels: Vec<_> = shown
        .drawing
        .labels
        .iter()
        .map(|l| l.text.as_str())
        .collect();
    assert_eq!(labels, ["Jan", "Feb", "Mar", "Apr"]);
    let sheet = state.active_sheet.clone();
    assert_eq!(
        state.sheet_map(SheetRoot::Cells, &sheet).get_deep_value(),
        cells
    );
    let stored = format!(
        "{:?}",
        state
            .sheet_map(SheetRoot::Floating, &sheet)
            .get_deep_value()
    );
    for text in ["Jan", "North", "40"] {
        assert!(!stored.contains(&format!("\"{text}\"")), "{text} is stored");
    }

    let outcome = state.enter_text(Pos::new(2), Pos::new(1), "25".to_owned());
    assert_eq!(told(&outcome).expect("the chart moved").changed.len(), 1);
    assert_eq!(values(&chart(&mut state))[0], [10.0, 25.0, 30.0, 40.0]);
}

/// A cell no chart reads sends no drawing.
#[test]
fn a_cell_outside_of_the_range_leaves_the_chart() {
    let mut state = sales(1);
    add(&mut state, rect(0, 0, 4, 2));
    let outcome = state.enter_text(Pos::new(9), Pos::new(9), "25".to_owned());
    assert!(told(&outcome).is_none());
}

/// `CHART-017`: a filtered row leaves the chart, and comes back.
#[test]
fn a_filtered_row_does_not_draw() {
    let mut state = sales(1);
    add(&mut state, rect(0, 0, 4, 2));
    select(&mut state, rect(1, 0, 1, 0));
    let kept = ["Jan", "Apr"].map(str::to_owned).to_vec();
    let outcome = state.handle_command(TrameCommand::ApplyFilterToActiveColumn {
        kind: crate::message::FilterKind::Values(kept),
    });
    assert!(told(&outcome).is_some(), "the view hears of it");
    assert_eq!(values(&chart(&mut state))[0], [10.0, 40.0]);
    state.handle_command(TrameCommand::ClearActiveFilter);
    assert_eq!(values(&chart(&mut state))[0].len(), 4);
}

/// The range follows its lines. An insert inside widens it, and a delete of
/// its end shrinks it. The undo of a delete of it all gives it back.
#[test]
fn the_range_follows_its_cells() {
    let mut state = sales(1);
    add(&mut state, rect(0, 0, 4, 2));
    state.insert_line(Pos::<Row>::new(2));
    assert_eq!(range(&chart(&mut state)), Some(rect(0, 0, 5, 2)));
    state.delete_line(Pos::<Row>::new(5));
    assert_eq!(range(&chart(&mut state)), Some(rect(0, 0, 4, 2)));
    select(&mut state, rect(0, 0, 4, 0));
    let outcome = state.handle_command(TrameCommand::DeleteSelectedRows);
    assert!(told(&outcome).is_some());
    assert_eq!(
        range(&chart(&mut state)),
        None,
        "the chart asks for a range"
    );
    state.handle_command(TrameCommand::Undo);
    assert_eq!(range(&chart(&mut state)), Some(rect(0, 0, 4, 2)));
}

/// The chart moves with its corner cell. With the line of the cell gone, it
/// stands on the line that takes its place.
#[test]
fn the_corner_follows_its_cell() {
    let mut state = sales(1);
    state.enter_text(Pos::new(9), Pos::new(4), "end".to_owned());
    add(&mut state, rect(0, 0, 4, 2));
    let cell = |state: &mut TrameState| views(state).pop().expect("one").place.cell;
    assert_eq!(cell(&mut state), at(7, 1));
    state.insert_line(Pos::<Row>::new(6));
    assert_eq!(cell(&mut state), at(8, 1));
    state.delete_line(Pos::<Row>::new(8));
    let after = views(&mut state).pop().expect("one").place;
    assert_eq!((after.cell, after.inset.y), (at(8, 1), Px::<Doc>::ZERO));
    state.handle_command(TrameCommand::Undo);
    assert_eq!(views(&mut state).pop().expect("one").place, place(8, 1));
}

/// `CHROME-278`: Fit to window counts the objects over the cells, so a chart
/// past the last filled cell shows whole. A chart alone on a sheet counts too.
#[test]
fn a_fit_counts_the_chart_past_the_cells() {
    let last = |state: &mut TrameState| {
        let asked = state.handle_command(TrameCommand::RequestUsedRange);
        assert!(asked.update.is_none(), "a query writes nothing");
        match &asked.display[..] {
            [TrameEvent::UsedRange { range }] => range.map(|range| range.bottom_right),
            other => panic!("one used range: {other:?}"),
        }
    };
    let mut state = sales(1);
    assert_eq!(last(&mut state), Some(at(4, 2)));
    // From the fifth column: 5 px in, 400 px over columns of 92 px, and 3 px
    // down, 270 px over rows of 26 px.
    let id = add(&mut state, rect(0, 0, 4, 2));
    let moved = FloatingWrite::Place {
        id,
        place: place(0, 4),
    };
    write(&mut state, moved);
    assert_eq!(last(&mut state), Some(at(10, 8)));

    let mut alone = TrameState::new();
    add(&mut alone, rect(0, 0, 4, 2));
    assert!(
        last(&mut alone).is_some(),
        "a chart alone is something to fit"
    );
}

/// A cut moves the range of the chart with its cells, as it moves a formula.
#[test]
fn a_cut_of_the_range_takes_the_chart_along() {
    let mut state = sales(1);
    add(&mut state, rect(0, 0, 4, 2));
    select(&mut state, rect(0, 0, 4, 2));
    let ticket = ambre_bus::CopyTicket::FIRST;
    let cut = state.handle_command(TrameCommand::CutRange(ticket));
    let payload = cut.display.into_iter().find_map(|event| match event {
        TrameEvent::Clipboard(_, payload) => Some(payload),
        _ => None,
    });
    let outcome = state.handle_command(TrameCommand::PasteCut {
        ticket,
        target: at(10, 4),
        payload: payload.expect("a cut answers a payload"),
    });
    assert!(told(&outcome).is_some());
    let shown = chart(&mut state);
    assert_eq!(range(&shown), Some(rect(10, 4, 14, 6)));
    assert_eq!(values(&shown)[1], [4.0, 5.0, 6.0, 7.0]);
}

/// `CHART-004`: a setting writes its own key, and the default none.
#[test]
fn each_setting_has_its_own_key() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let sheet = state.active_sheet.clone();
    let keys = |state: &TrameState| {
        let entry = state.floating_entry(&sheet, &id).expect("the chart");
        let mut keys: Vec<String> = entry.keys().map(|key| key.to_string()).collect();
        keys.sort_unstable();
        keys
    };
    let before = keys(&state);
    let set = |state: &mut TrameState, setting| {
        write(
            state,
            FloatingWrite::Set {
                id: id.clone(),
                settings: vec![setting],
            },
        );
    };
    set(&mut state, ChartSetting::Legend(LegendPlace::Right));
    let after = keys(&state);
    let new: Vec<_> = after.iter().filter(|key| !before.contains(key)).collect();
    assert_eq!(new, ["legend"]);
    set(&mut state, ChartSetting::Legend(LegendPlace::Below));
    assert_eq!(keys(&state), before);
}

/// The kind, a colour, a hidden series, the order and the text all reach the
/// drawing, and each undo takes one back.
#[test]
fn every_setting_reaches_the_drawing() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let first = chart(&mut state);
    let (north, south) = (line(&first, 0), line(&first, 1));
    let red = Rgb::from_bits(0x00C0_1010);
    write(
        &mut state,
        FloatingWrite::Set {
            id: id.clone(),
            settings: vec![
                ChartSetting::Kind(ChartKind::Combined),
                ChartSetting::Title(Some(Validated::new("Sales"))),
            ],
        },
    );
    for change in [
        SeriesChange::Look(SeriesSetting::Colour(Some(red))),
        SeriesChange::Look(SeriesSetting::Side(AxisSide::Second)),
        SeriesChange::Look(SeriesSetting::Shape(Some(SeriesShape::Line))),
    ] {
        write(
            &mut state,
            FloatingWrite::Series {
                id: id.clone(),
                series: south.clone(),
                change,
            },
        );
    }
    write(
        &mut state,
        FloatingWrite::Order {
            id: id.clone(),
            order: vec![south.clone(), north.clone()],
        },
    );
    let shown = chart(&mut state);
    assert_eq!(names(&shown), ["South", "North"]);
    assert_eq!(shown.drawing.look.kind, ChartKind::Combined);
    let look = shown.drawing.series[0].look;
    assert_eq!(
        (look.colour, look.side, look.shape),
        (Some(red), AxisSide::Second, Some(SeriesShape::Line))
    );
    write(
        &mut state,
        FloatingWrite::Series {
            id: id.clone(),
            series: north,
            change: SeriesChange::Shown(SeriesShown::Hidden),
        },
    );
    let hidden = chart(&mut state);
    assert_eq!(hidden.drawing.series.len(), 1);
    assert_eq!(hidden.series.len(), 2, "the panel still lists it");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(chart(&mut state), shown);
    for _ in 0..5 {
        state.handle_command(TrameCommand::Undo);
    }
    assert_eq!(chart(&mut state), first);
}

/// A new range keeps the settings of the lines both hold, and a chart may
/// read its series in rows.
#[test]
fn a_new_range_keeps_the_settings_of_its_lines() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 1));
    let red = Rgb::from_bits(0x00C0_1010);
    let north = line(&chart(&mut state), 0);
    write(
        &mut state,
        FloatingWrite::Series {
            id: id.clone(),
            series: north,
            change: SeriesChange::Look(SeriesSetting::Colour(Some(red))),
        },
    );
    let heads = ChartHeads {
        series: LineNames::Names,
        places: LineNames::Names,
    };
    let source = |series_in| ChartSource {
        range: rect(0, 0, 4, 2),
        series_in,
        heads,
    };
    write(
        &mut state,
        FloatingWrite::Source {
            id: id.clone(),
            source: source(SeriesIn::Columns),
        },
    );
    let both = chart(&mut state);
    assert_eq!(names(&both), ["North", "South"]);
    assert_eq!(both.drawing.series[0].look.colour, Some(red));
    write(
        &mut state,
        FloatingWrite::Source {
            id,
            source: source(SeriesIn::Rows),
        },
    );
    let turned = chart(&mut state);
    assert_eq!(names(&turned), ["Jan", "Feb", "Mar", "Apr"]);
    assert_eq!(values(&turned)[0], [10.0, 4.0]);
}

/// The kind follows the cells: days make lines at true distances, two columns
/// of numbers a scatter.
#[test]
fn the_cells_propose_the_kind() {
    let mut state = TrameState::with_peer(PeerId::new(1));
    fill(
        &mut state,
        &[
            ["Day", "Kilos", ""],
            ["46023", "3", ""],
            ["46024", "4", ""],
            ["46031", "5", ""],
        ],
    );
    select(&mut state, rect(1, 0, 3, 0));
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::StylePatch {
            format: Some(crate::CellFormat::Date),
            ..crate::StylePatch::default()
        },
    });
    add(&mut state, rect(0, 0, 3, 1));
    let shown = chart(&mut state);
    assert_eq!(shown.drawing.look.kind, ChartKind::Lines);
    let days: Vec<f64> = shown.drawing.series[0].runs[0]
        .iter()
        .map(|mark| mark.across.get())
        .collect();
    assert_eq!(days[1] - days[0], 1.0);
    assert_eq!(days[2] - days[1], 7.0);

    let mut points = TrameState::with_peer(PeerId::new(1));
    fill(
        &mut points,
        &[["1", "5", ""], ["4", "6", ""], ["9", "7", ""]],
    );
    add(&mut points, rect(0, 0, 2, 1));
    let shown = chart(&mut points);
    assert_eq!(shown.drawing.look.kind, ChartKind::Scatter);
    let across: Vec<f64> = shown.drawing.series[0].runs[0]
        .iter()
        .map(|mark| mark.across.get())
        .collect();
    assert_eq!(across, [1.0, 4.0, 9.0]);
}

/// `CHART-058`: a scatter reads its labels as X when at least half of the
/// filled ones hold a number. The panel then names the first that does not.
/// Otherwise its points stand at one, two and three.
#[test]
fn a_scatter_over_texts_counts_its_points() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let scatter = ChartSetting::Kind(ChartKind::Scatter);
    let settings = vec![scatter];
    write(&mut state, FloatingWrite::Set { id, settings });
    let mut with = |labels: [&str; 4]| {
        for (at, label) in labels.into_iter().enumerate() {
            state.enter_text(Pos::from_usize(at + 1), Pos::ZERO, label.to_owned());
        }
        let shown = chart(&mut state);
        assert_eq!(shown.drawing.series.len(), 2);
        let marks = shown.drawing.series[1].runs.iter().flatten();
        let across: Vec<f64> = marks.map(|mark| mark.across.get()).collect();
        (across, shown.unread)
    };
    let ranks = vec![1.0, 2.0, 3.0, 4.0];
    assert_eq!(with(["Jan", "Feb", "Mar", "Apr"]), (ranks.clone(), None));
    assert_eq!(with(["Jan", "12", "Mar", "Apr"]), (ranks.clone(), None));
    let half = (vec![12.0, 14.0], Some(at(1, 0)));
    assert_eq!(with(["Jan", "12", "Mar", "14"]), half);
    // An empty label counts on neither side.
    assert_eq!(with(["", "12", "Mar", ""]), (vec![12.0], Some(at(3, 0))));
    assert_eq!(with(["", "", "", ""]), (ranks, None));
}

/// `CHART-014`: the chart names the first cell it leaves out.
#[test]
fn a_text_among_the_numbers_is_named() {
    let mut state = sales(1);
    add(&mut state, rect(0, 0, 4, 2));
    assert_eq!(chart(&mut state).unread, None);
    state.enter_text(Pos::new(3), Pos::new(2), "n/a".to_owned());
    let shown = chart(&mut state);
    assert_eq!(shown.unread, Some(at(3, 2)));
    assert_eq!(values(&shown)[1], [4.0, 5.0, 7.0]);
}

/// A move keeps the size, a copy stands beside, and the stack has two ends.
#[test]
fn an_object_moves_copies_and_stacks() {
    let mut state = sales(1);
    let under = add(&mut state, rect(0, 0, 4, 2));
    let outcome = write(&mut state, FloatingWrite::Duplicate { id: under.clone() });
    let copy = told(&outcome)
        .and_then(|sheet| sheet.made.clone())
        .expect("a copy");
    let order = |state: &mut TrameState| -> Vec<Id<Floating>> {
        views(state).into_iter().map(|view| view.id).collect()
    };
    assert_eq!(order(&mut state), [under.clone(), copy.clone()]);
    assert_eq!(views(&mut state)[1].place, place(8, 2));
    write(
        &mut state,
        FloatingWrite::Stack {
            id: under.clone(),
            to: StackEnd::Front,
        },
    );
    assert_eq!(order(&mut state), [copy.clone(), under.clone()]);
    write(
        &mut state,
        FloatingWrite::Stack {
            id: under.clone(),
            to: StackEnd::Back,
        },
    );
    assert_eq!(order(&mut state), [under.clone(), copy.clone()]);
    write(
        &mut state,
        FloatingWrite::Place {
            id: copy.clone(),
            place: place(2, 5),
        },
    );
    assert_eq!(views(&mut state)[1].place, place(2, 5));
    let outcome = write(&mut state, FloatingWrite::Remove { id: copy.clone() });
    assert_eq!(
        told(&outcome).expect("it went").order,
        std::slice::from_ref(&under)
    );
    let outcome = state.handle_command(TrameCommand::Undo);
    assert_eq!(told(&outcome).expect("it is back").order, [under, copy]);
}

/// Two members of one workbook with one chart, Ana's then Bob's.
fn shared() -> (TrameState, TrameState, Id<Floating>) {
    let mut ana = sales(1);
    let id = add(&mut ana, rect(0, 0, 4, 2));
    let mut bob = TrameState::with_peer(PeerId::new(2));
    bob.apply_remote_snapshot(&ana.export_snapshot());
    (ana, bob, id)
}

fn exchange(ana: &mut TrameState, bob: &mut TrameState) {
    let news = |of: &TrameState, to: &TrameState| {
        let missing = loro::ExportMode::updates_owned(to.doc.oplog_vv());
        ambre_core::Payload::<ambre_core::DeltaBytes>::new(of.doc.export(missing).expect("a delta"))
    };
    let (from_ana, from_bob) = (news(ana, bob), news(bob, ana));
    ana.apply_remote(&from_bob);
    bob.apply_remote(&from_ana);
}

/// `CHART-005`: two settings changed at once are both kept.
#[test]
fn two_settings_at_once_are_both_kept() {
    let (mut ana, mut bob, id) = shared();
    let set = |state: &mut TrameState, setting| {
        write(
            state,
            FloatingWrite::Set {
                id: id.clone(),
                settings: vec![setting],
            },
        );
    };
    set(&mut ana, ChartSetting::Kind(ChartKind::Lines));
    set(&mut bob, ChartSetting::Title(Some(Validated::new("Sales"))));
    exchange(&mut ana, &mut bob);
    let shown = chart(&mut ana);
    assert_eq!(shown, chart(&mut bob));
    assert_eq!(shown.choices.look.kind, ChartKind::Lines);
    let title = shown.choices.look.title.expect("the title of Bob");
    assert_eq!(title.as_str(), "Sales");
}

/// `CHART-006`: a deleted chart is gone on both, whatever a peer wrote in it,
/// and the undo of the delete brings it back on both.
#[test]
fn a_chart_deleted_while_edited_is_gone_on_both() {
    let (mut ana, mut bob, id) = shared();
    let before = chart(&mut ana);
    write(&mut ana, FloatingWrite::Remove { id: id.clone() });
    write(
        &mut bob,
        FloatingWrite::Set {
            id,
            settings: vec![ChartSetting::Legend(LegendPlace::Right)],
        },
    );
    exchange(&mut ana, &mut bob);
    assert!(views(&mut ana).is_empty() && views(&mut bob).is_empty());
    ana.handle_command(TrameCommand::Undo);
    exchange(&mut ana, &mut bob);
    assert_eq!(chart(&mut ana), chart(&mut bob));
    assert_eq!(chart(&mut ana).source, before.source);
}

/// A peer deletes the line of the corner while the other moves the chart
/// there: it stands where it was drawn, on both.
#[test]
fn a_corner_on_a_line_a_peer_deleted_keeps_its_point() {
    let (mut ana, mut bob, id) = shared();
    ana.enter_text(Pos::new(9), Pos::new(4), "end".to_owned());
    exchange(&mut ana, &mut bob);
    ana.delete_line(Pos::<Row>::new(8));
    write(
        &mut bob,
        FloatingWrite::Place {
            id,
            place: place(8, 3),
        },
    );
    exchange(&mut ana, &mut bob);
    let stands = views(&mut ana).pop().expect("the chart").place;
    assert_eq!(stands, views(&mut bob).pop().expect("the chart").place);
    assert_eq!(stands, place(8, 3));
}

/// An object of a kind a later build writes stands as a frame, takes a move,
/// and loses nothing.
#[test]
fn a_kind_of_a_later_build_keeps_its_frame() {
    let mut state = sales(1);
    let id = add(&mut state, rect(0, 0, 4, 2));
    let sheet = state.active_sheet.clone();
    let entry = state.floating_entry(&sheet, &id).expect("the chart");
    entry.insert("kind", "drawing").expect("a word");
    entry.insert("strokes", "abc").expect("a payload");
    state.doc.commit();
    let shown = views(&mut state).pop().expect("the frame");
    assert_eq!(
        (shown.body, shown.place),
        (FloatingBody::Later, place(7, 1))
    );
    write(
        &mut state,
        FloatingWrite::Place {
            id: id.clone(),
            place: place(1, 1),
        },
    );
    assert_eq!(
        views(&mut state).pop().expect("the frame").place,
        place(1, 1)
    );
    assert!(entry.get("strokes").is_some());
    write(&mut state, FloatingWrite::Duplicate { id });
    assert_eq!(views(&mut state).len(), 1, "no copy that loses its content");
}

/// Add a chart that sets every key an object can hold: the scenario of the
/// belts that freeze the schema.
pub(in crate::logic) fn chart_of_every_key(state: &mut TrameState) {
    let words = |text: &str| Some(Validated::new(text));
    let axis = |role, number: f64| {
        [
            AxisSetting::Title(words("t")),
            AxisSetting::Lowest(Bounded::new(number)),
            AxisSetting::Highest(Bounded::new(number + 1.0)),
            AxisSetting::Step(Bounded::new(0.25)),
            AxisSetting::Format(Some(Validated::new("0.0"))),
            AxisSetting::Grid(GridLines::Hidden),
        ]
        .map(|setting| ChartSetting::Axis(role, setting))
    };
    let mut choices = ChartChoices::default();
    let whole = [
        ChartSetting::Kind(ChartKind::Combined),
        ChartSetting::Stacking(Stacking::Full),
        ChartSetting::Title(words("t")),
        ChartSetting::Legend(LegendPlace::Right),
        ChartSetting::Labels(Some(ValueLabels::Value)),
        ChartSetting::Empty(EmptyCells::Zero),
        ChartSetting::Gap(Bounded::<BarGap>::of_u8::<7>()),
        ChartSetting::Order(BarOrder::FromFoot),
        ChartSetting::Places(Some(FileAcross::Dates)),
    ];
    whole
        .into_iter()
        .chain(axis(AxisRole::Across, 1.0))
        .chain(axis(AxisRole::Main, 2.0))
        .chain(axis(AxisRole::Second, 3.0))
        .for_each(|setting| setting.apply(&mut choices));
    let row = state.index.row_id(Pos::new(1)).expect("the second row");
    let mut line = LineRecord {
        shown: SeriesShown::Hidden,
        ..LineRecord::default()
    };
    for setting in [
        SeriesSetting::Colour(Some(Rgb::from_bits(0x0001_0203))),
        SeriesSetting::Shape(Some(SeriesShape::Area)),
        SeriesSetting::Side(AxisSide::Second),
        SeriesSetting::Markers(MarkerDots::Hidden),
        SeriesSetting::Smoothing(Smoothing::Smooth),
    ] {
        setting.apply(&mut line.look);
    }
    let place = FloatingPlace {
        cell: at(1, 1),
        ..place(1, 1)
    };
    let sheet = state.active_sheet.clone();
    let record = FloatingRecord {
        corner: Some(state.corner_of(&place)),
        size: Some(place.size),
        tie: CornerTie::MovesAndSizes,
        stack: 2.0,
        description: "d".to_owned(),
        body: Body::Chart(Box::new(ChartRecord {
            range: Some(FollowingRange::on(&sheet, rect(0, 0, 2, 1), &state.index)),
            series_in: SeriesIn::Rows,
            heads: ChartHeads {
                series: LineNames::Values,
                places: LineNames::Values,
            },
            order: vec![row],
            lines: std::iter::once((row, line)).collect(),
            choices,
            solid: Some(ambre_chart::Solid::default()),
        })),
    };
    state
        .create_floating(&sheet, &Id::from_text("chart".to_owned()), &record)
        .expect("the chart is written");
    state.doc.commit();
}

/// Each key of an object reads back as it was written.
#[test]
fn a_record_reads_back_as_it_was_written() {
    let mut state = sales(1);
    chart_of_every_key(&mut state);
    let sheet = state.active_sheet.clone();
    let (_, first) = state.floating_records(&sheet).pop().expect("the chart");
    let id = Id::from_text("copy".to_owned());
    state.create_floating(&sheet, &id, &first).expect("written");
    let read = state.floating_records(&sheet);
    let copy = read
        .into_iter()
        .find(|(held, _)| *held == id)
        .expect("a copy");
    assert_eq!(copy.1, first);
    let chart = first.body.into_chart().expect("a chart");
    assert_eq!(chart.order.len(), 1);
    assert_eq!(chart.choices.look.stacking, Stacking::Full);
}

/// The charts of a sheet through a file.
#[cfg(not(target_arch = "wasm32"))]
#[path = "files_tests.rs"]
mod files;

/// `CHART-057`: each kind over each shape of range draws the colour of a
/// series, or says why in its box.
#[test]
fn each_kind_draws_or_says_why_over_each_range() {
    use crate::render::lay_object;
    use ambre_chart::ChartInks;
    use ambre_draw::testing::{DrawOp, RecordingSurface, shipped_font_context};

    let sheets: [(&str, &[[&str; 3]], CellRect); 13] = [
        ("names and two series", &SALES, rect(0, 0, 4, 2)),
        (
            "numbers alone",
            &[["1", "5", "2"], ["4", "6", "1"], ["9", "7", "3"]],
            rect(0, 0, 2, 2),
        ),
        ("one column of numbers", &SALES, rect(1, 1, 4, 1)),
        ("one column and its name", &SALES, rect(0, 1, 4, 1)),
        ("one column of names", &SALES, rect(0, 0, 4, 0)),
        ("one row of numbers", &SALES, rect(1, 1, 1, 2)),
        ("one row and its name", &SALES, rect(1, 0, 1, 2)),
        ("one cell", &SALES, rect(1, 1, 1, 1)),
        (
            "some below zero",
            &[["", "N", "S"], ["Jan", "-3", "4"], ["Feb", "5", "-6"]],
            rect(0, 0, 2, 2),
        ),
        (
            "all below zero",
            &[["", "N", "S"], ["Jan", "-3", "-4"], ["Feb", "-5", "-6"]],
            rect(0, 0, 2, 2),
        ),
        (
            "holes",
            &[
                ["", "N", "S"],
                ["Jan", "", "4"],
                ["", "5", ""],
                ["Mar", "", "2"],
            ],
            rect(0, 0, 3, 2),
        ),
        (
            "names alone",
            &[["a", "b", "c"], ["d", "e", "f"], ["g", "h", "i"]],
            rect(0, 0, 2, 2),
        ),
        ("nothing", &[["", "", ""]], rect(0, 0, 3, 2)),
    ];
    let mut fonts = shipped_font_context();
    let mut layout_cx = ambre_draw::LayoutContext::new();
    let mut silent = Vec::new();
    for (name, rows, range) in sheets {
        for kind in ChartKind::ALL {
            let mut state = TrameState::with_peer(PeerId::new(1));
            fill(&mut state, rows);
            let id = add(&mut state, range);
            let settings = vec![ChartSetting::Kind(kind)];
            write(&mut state, FloatingWrite::Set { id, settings });
            let body = FloatingBody::Chart(Box::new(chart(&mut state)));
            let mut shaper = ambre_chart::Shaper {
                font_cx: &mut fonts,
                layout_cx: &mut layout_cx,
            };
            let size = Size::new(Px::new(400.0), Px::new(270.0));
            let laid = lay_object(&body, size, &mut shaper);
            let mut surface = RecordingSurface::new();
            laid.paint(&ChartInks::LIGHT, &mut surface);
            let inks = ChartInks::LIGHT.series;
            let marked = surface.ops().iter().any(|op| match op {
                DrawOp::FillPath { color } => color.is_some_and(|ink| inks.contains(&ink)),
                DrawOp::StrokePath { color, bounds, .. } => {
                    let long = bounds.width() + bounds.height() > 0.0;
                    long && color.is_some_and(|ink| inks.contains(&ink))
                }
                _ => false,
            });
            let FloatingBody::Chart(chart) = &body else {
                panic!("a chart");
            };
            let says = chart.source.is_none() || chart.drawing.blank().is_some();
            let written = surface
                .ops()
                .iter()
                .any(|op| matches!(op, DrawOp::Glyphs { .. }));
            if marked == says || !written {
                silent.push(format!("{kind:?} over {name}: {marked} {says} {written}"));
            }
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

/// `PIVOT-012`: a chart over a pivot table draws its figures and follows them.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_chart_reads_the_figures_of_a_pivot_table() {
    let mut state = crate::logic::pivot::orders(1);
    crate::logic::pivot::by_region(&mut state, at(0, 4));
    add(&mut state, rect(0, 4, 2, 5));
    assert_eq!(values(&chart(&mut state)), [[15.0, 21.0]]);
    state.enter_text(Pos::new(1), Pos::new(2), "100");
    assert_eq!(values(&chart(&mut state)), [[105.0, 21.0]]);
}

/// `PIVOT-012`: a series over a table no cell stands under keeps its settings
/// once a cell is written there.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_series_past_the_stored_cells_keeps_its_settings() {
    let mut state = crate::logic::pivot::orders(1);
    crate::logic::pivot::by_region(&mut state, at(0, 4));
    let id = add(&mut state, rect(0, 4, 2, 5));
    let series = line(&chart(&mut state), 0);
    write(
        &mut state,
        FloatingWrite::Series {
            id,
            series: series.clone(),
            change: SeriesChange::Shown(SeriesShown::Hidden),
        },
    );
    state.enter_text(Pos::new(8), Pos::new(6), "a note");
    let drawn = chart(&mut state);
    assert_eq!(line(&drawn, 0), series);
    assert_eq!(drawn.series[0].shown, SeriesShown::Hidden);
}
