use super::*;
use crate::logic::test_support::rect;
#[cfg(not(target_arch = "wasm32"))]
use proptest::prelude::*;

const LOW: Rgb = Rgb::from_channels(0, 0, 0);
const MIDDLE: Rgb = Rgb::from_channels(100, 0, 0);
const HIGH: Rgb = Rgb::from_channels(100, 200, 0);
const MARK: CondStyle = CondStyle {
    fg: None,
    bg: Some(Rgb::WHITE),
    bold: Weight::Bold,
};

const SCALE: CondFormatKind = CondFormatKind::ColorScale2 {
    min_color: LOW,
    max_color: HIGH,
};
const BAR: CondFormatKind = CondFormatKind::DataBar { color: HIGH };

/// Column A holding `texts`, with `rule` over its first ten rows.
fn over(texts: &[&str], rule: CondFormatKind) -> TrameState {
    let mut state = TrameState::new();
    for (row, text) in (0..).zip(texts) {
        put(&mut state, row, text);
    }
    state.handle_command(TrameCommand::AddCondFormat {
        sheet_id: state.active_sheet.clone(),
        range: rect(0, 0, 9, 0),
        rule,
        style: MARK,
    });
    state
}

fn put(state: &mut TrameState, row: u32, text: &str) -> TrameOutcome {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(0), text.to_owned())
}

fn drawn(state: &TrameState, rows: u32) -> Vec<crate::DisplayCell> {
    state.pack_cells(rect(0, 0, rows - 1, 0))
}

/// The channels each cell of the first `rows` rows is filled with.
fn fills(state: &TrameState, rows: u32) -> Vec<Option<[u8; 3]>> {
    drawn(state, rows)
        .iter()
        .map(|cell| cell.bg.map(Rgb::channels))
        .collect()
}

/// The two ends of the bar of each cell.
fn bars(state: &TrameState, rows: u32) -> Vec<Option<(f32, f32)>> {
    drawn(state, rows)
        .iter()
        .map(|cell| cell.bar.map(|bar| (bar.from.get(), bar.to.get())))
        .collect()
}

/// `TRAME-428`: a scale gives each number the colour of its place between the
/// lowest and the highest one. A word and an empty cell take none.
#[test]
fn a_scale_colours_each_number_by_its_place() {
    let state = over(&["0", "5", "word", "", "10"], SCALE);
    let half = Some([50, 100, 0]);
    assert_eq!(
        fills(&state, 5),
        [Some([0, 0, 0]), half, None, None, Some([100, 200, 0])]
    );
    let one = over(&["7", "7"], SCALE);
    assert_eq!(
        fills(&one, 1),
        [Some([0, 0, 0])],
        "one number is the lowest"
    );
    let none = over(&["word"], SCALE);
    assert_eq!(fills(&none, 1), [None]);
}

/// `TRAME-UI-335`: a text over a scale takes the ink that reads on its fill,
/// unless its cell names a colour.
#[test]
fn a_text_over_a_scale_reads() {
    let rule = CondFormatKind::ColorScale2 {
        min_color: Rgb::BLACK,
        max_color: Rgb::WHITE,
    };
    let mut state = over(&["0", "5", "10"], rule);
    let inks =
        |state: &TrameState| -> Vec<_> { drawn(state, 3).iter().map(|cell| cell.fg).collect() };
    let shown = inks(&state);
    assert_eq!((shown[0], shown[2]), (Some(Rgb::WHITE), Some(Rgb::BLACK)));
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(0),
        col: Pos::<Col>::new(0),
        corner_row: Pos::<Row>::new(0),
        corner_col: Pos::<Col>::new(0),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: crate::StylePatch {
            fg: Some(Some(HIGH)),
            ..Default::default()
        },
    });
    assert_eq!(inks(&state)[0], Some(HIGH));
}

/// `TRAME-432`: the second of three colours stands on the median, not halfway
/// between the two ends.
#[test]
fn the_middle_colour_stands_on_the_median() {
    let rule = CondFormatKind::ColorScale3 {
        min_color: LOW,
        mid_color: MIDDLE,
        max_color: HIGH,
    };
    let state = over(&["1", "2", "1002"], rule.clone());
    let ends = [Some([0, 0, 0]), Some([100, 0, 0]), Some([100, 200, 0])];
    assert_eq!(fills(&state, 3), ends);
    let state = over(&["0", "2", "4", "100"], rule);
    let shown = fills(&state, 3);
    assert_eq!(shown[1], Some([67, 0, 0]), "the median is 3");
    assert_eq!(shown[2], Some([100, 2, 0]));
}

/// `TRAME-429`: a bar starts at zero, and one below zero goes the other way.
#[test]
fn a_bar_starts_at_zero() {
    let state = over(&["-5", "0", "15", "word"], BAR);
    assert_eq!(
        bars(&state, 4),
        [
            Some((0.0, 0.25)),
            Some((0.25, 0.25)),
            Some((0.25, 1.0)),
            None
        ]
    );
    let state = over(&["5", "10"], BAR);
    assert_eq!(bars(&state, 2), [Some((0.0, 0.5)), Some((0.0, 1.0))]);
    let state = over(&["-5", "-10"], BAR);
    assert_eq!(bars(&state, 2), [Some((0.5, 1.0)), Some((0.0, 1.0))]);
    assert!(
        drawn(&state, 1)[0].bg.is_none(),
        "the fill of the cell stays"
    );
}

/// `TRAME-430`: a ranking marks as many numbers as it names, and every number
/// equal to the last one marked.
#[test]
fn a_ranking_marks_its_numbers_and_their_ties() {
    let share = |n| Bounded::<Percent>::new(n).expect("a share");
    let marks = |rule| {
        let state = over(&["1", "9", "9", "word", "4"], rule);
        drawn(&state, 5)
            .iter()
            .map(|cell| if cell.bg.is_some() { 'x' } else { '.' })
            .collect::<String>()
    };
    for (rule, marked) in [
        (CondFormatKind::TopN(Count::new(1)), ".xx.."),
        (CondFormatKind::TopN(Count::new(3)), ".xx.x"),
        (CondFormatKind::TopN(Count::new(99)), "xxx.x"),
        (CondFormatKind::TopN(Count::ZERO), "....."),
        (CondFormatKind::BottomN(Count::new(2)), "x...x"),
        (CondFormatKind::TopNPercent(share(50.0)), ".xx.."),
        (CondFormatKind::BottomNPercent(share(10.0)), "x...."),
        (CondFormatKind::BottomNPercent(share(0.0)), "....."),
    ] {
        assert_eq!(marks(rule.clone()), marked, "{rule:?}");
    }
}

/// `TRAME-357`: a write in the range of a scale repaints the range, and one
/// outside repaints its own cell alone.
#[test]
fn a_write_repaints_the_range_it_moves() {
    let mut state = over(&["0", "5", "10"], SCALE);
    let told = |out: &TrameOutcome| {
        out.display.iter().find_map(|event| match event {
            TrameEvent::CellsChanged { range, .. } => Some(*range),
            _ => None,
        })
    };
    let out = put(&mut state, 2, "20");
    assert_eq!(told(&out), Some(rect(0, 0, 9, 0)));
    assert_eq!(fills(&state, 2)[1], Some([25, 50, 0]));
    let beside = state.enter_text(Pos::<Row>::new(1), Pos::<Col>::new(1), "3".to_owned());
    assert_eq!(told(&beside), Some(rect(1, 1, 1, 1)));
}

/// `TRAME-431`: the kept result follows a formula, a deleted row, a sort of
/// the rows and an undo. Each read here checks it against a new pass.
#[test]
fn the_kept_result_follows_every_change() {
    let mut state = over(&["=B1", "5", "10"], SCALE);
    let read = |state: &TrameState| fills(state, 4);
    let first = read(&state);
    let revision = state.engine.revision();
    assert_eq!(read(&state), first, "a second read changes nothing");
    assert!(state.engine.revision() == revision, "a read drops no pass");
    state.enter_text(Pos::<Row>::new(0), Pos::<Col>::new(1), "20".to_owned());
    let formula = read(&state);
    assert_eq!(
        formula[0],
        Some([100, 200, 0]),
        "the formula is the highest"
    );
    state.delete_line(Pos::<Row>::new(0));
    assert_eq!(read(&state)[1], Some([100, 200, 0]), "ten is the highest");
    state.handle_command(TrameCommand::Undo);
    assert_eq!(read(&state), formula);
    state.handle_command(TrameCommand::Redo);
    assert_eq!(read(&state)[1], Some([100, 200, 0]));
    // The rule keeps its rectangle through a sort, so another number leaves
    // it: ten before, zero after.
    let texts: Vec<String> = (0..11).map(|n| n.to_string()).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut state = over(&texts, SCALE);
    assert_eq!(fills(&state, 10)[9], Some([100, 200, 0]), "nine");
    state.handle_command(TrameCommand::SortSheetDesc);
    let sorted = fills(&state, 10);
    assert_eq!(sorted[0], Some([100, 200, 0]), "ten");
    assert_eq!(sorted[9], Some([0, 0, 0]), "one");
}

/// Numbers at the two ends of the scale give a finite place.
#[test]
fn the_largest_numbers_have_a_place() {
    let state = over(&["1.7e308", "-1.7e308", "0"], BAR);
    let [Some(high), Some(low), Some(zero)] = bars(&state, 3)[..] else {
        panic!("three bars");
    };
    assert_eq!((high, low, zero), ((0.5, 1.0), (0.0, 0.5), (0.5, 0.5)));
}

#[cfg(not(target_arch = "wasm32"))]
proptest! {
    /// `TRAME-430`, `TRAME-432`: the selections agree with a sort.
    #[test]
    fn a_selection_agrees_with_a_sort(
        numbers in proptest::collection::vec(-1.0e9..1.0e9_f64, 1..40),
        count in 1..50_usize,
    ) {
        let mut sorted = numbers.clone();
        sorted.sort_by(f64::total_cmp);
        let len = sorted.len();
        let nth = count.min(len);
        prop_assert_eq!(lowest(&mut numbers.clone(), count), Some(sorted[nth - 1]));
        prop_assert_eq!(highest(&mut numbers.clone(), count), Some(sorted[len - nth]));
        let middle = sorted[(len - 1) / 2].midpoint(sorted[len / 2]);
        prop_assert_eq!(median(&mut numbers.clone()), Some(middle));
    }
}
