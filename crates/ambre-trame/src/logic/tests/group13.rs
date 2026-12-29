// ambre-trame/src/logic/tests/group13.rs
// TrameState unit tests (group 13): the data tools and the formats. The sort,
// the shared filter, the cell styles and the number formats. Helpers via
// `use super::*`.

use super::*;
use crate::logic::document::schema::{SheetContainer, SheetRoot};
use crate::{BorderEdit, BorderLine, BorderPen, BorderPreset, CellFormat, StylePatch};
use ambre_core::Rgb;
use ambre_core::index::{Len, Pos};
use ambre_core::{CellHAlign, CellVAlign};
use loro::LoroValue;

const COL_1: Pos<Col> = Pos::<Col>::new(1);
const ROWS_1: Len<Row> = Len::<Row>::new(1);

/// Select the rectangle `(r1, c1)`-`(r2, c2)`, the active cell at its far corner.
fn select(state: &mut TrameState, r1: u32, c1: u32, r2: u32, c2: u32) {
    state.handle_command(TrameCommand::SetActiveCell {
        row: Pos::<Row>::new(r2),
        col: Pos::<Col>::new(c2),
        corner_row: Pos::<Row>::new(r1),
        corner_col: Pos::<Col>::new(c1),
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

fn set(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.enter_text(Pos::<Row>::new(row), Pos::<Col>::new(col), text.to_owned());
}

fn style(state: &mut TrameState, patch: StylePatch) -> TrameOutcome {
    state.handle_command(TrameCommand::SetCellStyle { patch })
}

/// The deep value of one map of the default sheet.
fn deep(state: &TrameState, root: SheetRoot) -> LoroValue {
    state
        .doc
        .get_map(SheetContainer::of(root, &default_sheet()).as_str())
        .get_deep_value()
}

fn cells(state: &TrameState) -> LoroValue {
    deep(state, SheetRoot::Cells)
}

fn style_entries(state: &TrameState) -> usize {
    match deep(state, SheetRoot::CellStyle) {
        LoroValue::Map(m) => m.len(),
        other => panic!("the style container: {other:?}"),
    }
}

fn sort(state: &mut TrameState, rows: (u32, u32), col: u32, ascending: bool) -> TrameOutcome {
    state.sort_rect(
        crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(rows.0), Pos::<Col>::new(0)),
            crate::CellPos::new(Pos::<Row>::new(rows.1), Pos::<Col>::new(1)),
        ),
        Len::<Col>::new(col),
        if ascending {
            SortOrder::Ascending
        } else {
            SortOrder::Descending
        },
        HeaderRow::Absent,
    )
}

/// Sort the rows from the first to `last` by A, then by B.
fn sort_by_both(state: &mut TrameState, last: u32) {
    let level = |col| SortKey {
        col: Len::<Col>::new(col),
        order: SortOrder::Ascending,
    };
    state.sort_rect_multi(
        crate::CellRect::spanning(
            crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
            crate::CellPos::new(Pos::<Row>::new(last), Pos::<Col>::new(1)),
        ),
        vec![level(0), level(1)],
        HeaderRow::Absent,
    );
}

fn filter(state: &mut TrameState, col: u32, kind: FilterKind) -> TrameOutcome {
    state.filter_column(Pos::<Col>::new(col), kind)
}

fn greater_than(value: &str) -> FilterKind {
    FilterKind::Condition {
        op: FilterOp::Gt,
        value: value.to_owned(),
    }
}

/// A patch that changes no attribute writes nothing: no line, no delta, no
/// undo item. The undo after it takes back the edit before it (`TRAME-189`).
#[test]
fn an_empty_style_patch_writes_nothing() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "kept");
    select(&mut state, 0, 0, 40, 6);
    let before = state.doc.len_ops();
    let out = style(&mut state, StylePatch::default());
    assert!(out.update.is_none());
    assert_eq!(state.doc.len_ops(), before);
    state.handle_command(TrameCommand::Undo);
    assert_eq!(read_cell(&mut state, 0, 0), "");
}

/// A cell returned to the default style leaves no entry in the style
/// container (`TRAME-096`).
#[test]
fn a_cell_back_to_the_default_style_leaves_no_entry() {
    let mut state = TrameState::new();
    select(&mut state, 0, 0, 0, 0);
    style(
        &mut state,
        StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            bg: Some(Some(Rgb::from_bits(0x00ff_0000))),
            ..Default::default()
        },
    );
    assert_eq!(style_entries(&state), 1);
    style(
        &mut state,
        StylePatch {
            bold: Some(ambre_core::Weight::Regular),
            bg: Some(None),
            ..Default::default()
        },
    );
    assert_eq!(style_entries(&state), 0);
}

/// Each preset over a 3x3 selection reaches only the edges it names
/// (`TRAME-099`). The edge count tells the presets apart on its own.
#[test]
fn a_border_preset_reaches_only_its_edges() {
    // [top, right, bottom, left] of the cell at (r, c), for each preset.
    type Edges = fn(u32, u32) -> [bool; 4];
    let cases: [(BorderPreset, usize, Edges); 10] = [
        (BorderPreset::None, 0, |_, _| [false; 4]),
        (BorderPreset::All, 36, |_, _| [true; 4]),
        (BorderPreset::Outline, 12, |r, c| {
            [r == 0, c == 2, r == 2, c == 0]
        }),
        (BorderPreset::Inner, 24, |r, c| [r > 0, c < 2, r < 2, c > 0]),
        (BorderPreset::InnerHorizontal, 12, |r, _| {
            [r > 0, false, r < 2, false]
        }),
        (BorderPreset::InnerVertical, 12, |_, c| {
            [false, c < 2, false, c > 0]
        }),
        (BorderPreset::Top, 3, |r, _| [r == 0, false, false, false]),
        (BorderPreset::Bottom, 3, |r, _| {
            [false, false, r == 2, false]
        }),
        (BorderPreset::Left, 3, |_, c| [false, false, false, c == 0]),
        (BorderPreset::Right, 3, |_, c| [false, c == 2, false, false]),
    ];
    for (preset, count, expected) in cases {
        let mut state = TrameState::new();
        select(&mut state, 0, 0, 2, 2);
        style(
            &mut state,
            StylePatch {
                border: Some(BorderEdit {
                    preset,
                    pen: BorderPen {
                        line: BorderLine::Solid,
                        colour: None,
                    },
                }),
                ..Default::default()
            },
        );
        let mut seen = 0;
        for r in 0..3 {
            for c in 0..3 {
                let b = state
                    .styles
                    .get(&at(r, c))
                    .map(|s| s.borders)
                    .unwrap_or_default();
                let got = [
                    b.top.is_some(),
                    b.right.is_some(),
                    b.bottom.is_some(),
                    b.left.is_some(),
                ];
                assert_eq!(got, expected(r, c), "{preset:?} at ({r}, {c})");
                seen += got.iter().filter(|&&e| e).count();
            }
        }
        assert_eq!(seen, count, "{preset:?}");
    }
}

/// A preset changes no edge it does not name, and neither the fill, the
/// alignment nor the text of a cell (`CHROME-647`).
#[test]
fn a_border_preset_keeps_the_rest_of_the_cell() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "kept");
    select(&mut state, 0, 0, 0, 0);
    let double = BorderPen {
        line: BorderLine::Double,
        colour: Some(Rgb::from_bits(0x20_40C0)),
    };
    style(
        &mut state,
        StylePatch {
            bg: Some(Some(Rgb::from_bits(0xFF_EE00))),
            h_align: Some(CellHAlign::Right),
            v_align: Some(CellVAlign::Middle),
            border: Some(BorderEdit {
                preset: BorderPreset::Left,
                pen: double,
            }),
            ..Default::default()
        },
    );
    let before = state.styles.get(&at(0, 0)).cloned().expect("a style");
    let dashed = BorderPen {
        line: BorderLine::Dashed,
        colour: None,
    };
    style(
        &mut state,
        StylePatch {
            border: Some(BorderEdit {
                preset: BorderPreset::Top,
                pen: dashed,
            }),
            ..Default::default()
        },
    );
    let mut expected = before;
    expected.borders.top = Some(dashed);
    assert_eq!(state.styles.get(&at(0, 0)), Some(&expected));
    assert_eq!(state.cell_text(at(0, 0)), "kept");
}

/// The style write resolves each preset through the one resolver Prose
/// calls too, and names no edge of a preset itself (`CHROME-637`).
#[test]
fn the_style_write_resolves_presets_through_the_shared_resolver() {
    let source = include_str!("../styles.rs");
    assert!(source.contains("ambre_bus::app::grid::preset_edges("));
    for variant in ["Outline", "Inner", "Top", "Bottom", "Left", "Right", "All"] {
        assert!(
            !source.contains(&format!("BorderPreset::{variant}")),
            "the write resolves {variant} itself"
        );
    }
}

/// A restyle across a merge styles the master and leaves every covered cell
/// without a style of its own (`TRAME-098`).
#[test]
fn a_covered_cell_takes_no_style() {
    let mut state = TrameState::new();
    state.merge_rect(crate::CellRect::spanning(
        crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        crate::CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)),
    ));
    select(&mut state, 0, 0, 2, 2);
    style(
        &mut state,
        StylePatch {
            bg: Some(Some(Rgb::from_bits(0x0000_ff00))),
            border: Some(BorderEdit {
                preset: BorderPreset::All,
                pen: BorderPen {
                    line: BorderLine::Thick,
                    colour: None,
                },
            }),
            ..Default::default()
        },
    );
    assert!(state.styles.contains_key(&at(0, 0)), "the master is styled");
    for covered in [at(0, 1), at(1, 0), at(1, 1)] {
        assert!(!state.styles.contains_key(&covered), "{covered:?}");
    }
    // Nine cells, three covered: six entries reach the document.
    assert_eq!(style_entries(&state), 6);
}

/// Styling a selection leaves every value in it as it was: the text, the
/// formula and what they compute (`TRAME-191`).
#[test]
fn styling_keeps_every_value() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "12");
    set(&mut state, 0, 1, "=A1*2");
    set(&mut state, 0, 2, "word");
    let before = cells(&state);
    select(&mut state, 0, 0, 0, 2);
    style(
        &mut state,
        StylePatch {
            bold: Some(ambre_core::Weight::Bold),
            format: Some(CellFormat::Number),
            decimals: Some(ambre_core::Bounded::new(0)),
            ..Default::default()
        },
    );
    assert_eq!(cells(&state), before);
    assert_eq!(read_raw(&mut state, 0, 1), "=A1*2");
    assert_eq!(read_cell(&mut state, 0, 1), "24");
    assert_eq!(read_cell(&mut state, 0, 2), "word");
}

/// Styling a selection moves neither the cursor nor the selection
/// (`TRAME-192`).
#[test]
fn styling_keeps_the_selection() {
    let mut state = TrameState::new();
    select(&mut state, 1, 1, 3, 4);
    let (active, bounds) = (state.active, state.selection_bounds());
    style(&mut state, bold_patch());
    style(
        &mut state,
        StylePatch {
            border: Some(BorderEdit {
                preset: BorderPreset::Outline,
                ..Default::default()
            }),
            ..Default::default()
        },
    );
    assert_eq!(state.active, active);
    assert_eq!(state.selection_bounds(), bounds);
    assert_eq!(state.selected_cells().len(), 12);
}

/// A word under a number format shows unchanged (`TRAME-103`).
#[test]
fn a_word_ignores_its_number_format() {
    for format in [
        CellFormat::Number,
        CellFormat::Percent,
        CellFormat::Currency,
        CellFormat::Scientific,
        CellFormat::Fraction,
    ] {
        let mut state = TrameState::new();
        set(&mut state, 0, 0, "rain");
        select(&mut state, 0, 0, 0, 0);
        style(
            &mut state,
            StylePatch {
                format: Some(format.clone()),
                ..Default::default()
            },
        );
        assert_eq!(read_cell(&mut state, 0, 0), "rain", "{format:?}");
    }
}

/// A step of the decimal count changes how a value reads, never the value.
/// The engine holds the same result, the document the same text
/// (`TRAME-158`).
#[test]
fn a_decimal_step_keeps_the_computed_value() {
    let mut state = TrameState::new();
    set(&mut state, 0, 0, "=1/3");
    select(&mut state, 0, 0, 0, 0);
    style(
        &mut state,
        StylePatch {
            format: Some(CellFormat::Number),
            decimals: Some(ambre_core::Bounded::new(2)),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 0, 0), "0.33");
    let id = state.active_cell_id(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)));
    let value = format!("{:?}", state.engine.evaluated_value(id));
    let before = cells(&state);
    style(
        &mut state,
        StylePatch {
            decimals_step: Some(crate::DecimalsStep::new(2)),
            ..Default::default()
        },
    );
    assert_eq!(read_cell(&mut state, 0, 0), "0.3333");
    assert_eq!(format!("{:?}", state.engine.evaluated_value(id)), value);
    assert_eq!(cells(&state), before);
}

/// A filter over a column of formulas tests what they compute: their text,
/// `=2*3`, is no number at all (`TRAME-FEAT-034`).
#[test]
fn a_filter_reads_the_computed_value() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["=2*3", "=1+1", "=4*2"]);
    filter(&mut state, 0, greater_than("5"));
    assert!(!is_filtered(&mut state, 0, 0), "6 shows");
    assert!(is_filtered(&mut state, 1, 0), "2 hides");
    assert!(!is_filtered(&mut state, 2, 0), "8 shows");
    filter(&mut state, 0, FilterKind::Values(vec!["8".to_owned()]));
    assert!(is_filtered(&mut state, 0, 0), "6 hides");
    assert!(!is_filtered(&mut state, 2, 0), "8 shows");
}

/// A second filter replaces the first: the rows the first hid show again.
#[test]
fn a_second_filter_replaces_the_first() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "9", "9"]);
    set(&mut state, 0, 1, "9");
    set(&mut state, 1, 1, "1");
    set(&mut state, 2, 1, "9");
    filter(&mut state, 0, greater_than("5"));
    assert!(is_filtered(&mut state, 0, 0));
    let out = filter(&mut state, 1, greater_than("5"));
    assert!(!is_filtered(&mut state, 0, 0), "the first filter is gone");
    assert!(is_filtered(&mut state, 1, 0));
    assert!(!is_filtered(&mut state, 2, 0));
    assert!(out.display.iter().any(|e| matches!(
        e,
        TrameEvent::FilterApplied {
            hidden_row_count: ROWS_1,
            col: COL_1
        }
    )));
}

/// Applying a filter and clearing it leave every cell of the sheet as it was,
/// in every column (`TRAME-FEAT-035`, `TRAME-FEAT-039`).
#[test]
fn a_filter_and_its_clear_keep_every_cell() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "5", "9"]);
    set(&mut state, 0, 1, "a");
    set(&mut state, 1, 2, "=SUM(A1:A3)");
    set(&mut state, 2, 3, "=SUBTOTAL(9,A1:A3)");
    let before = cells(&state);
    let total = read_cell(&mut state, 1, 2);
    filter(&mut state, 0, greater_than("4"));
    assert!(is_filtered(&mut state, 0, 0));
    assert_eq!(cells(&state), before, "the apply");
    assert_eq!(read_cell(&mut state, 1, 2), total);
    state.unfilter();
    assert!(!is_filtered(&mut state, 0, 0));
    assert_eq!(cells(&state), before, "the clear");
    assert_eq!(read_cell(&mut state, 1, 2), total);
}

/// A sort moves rows and rewrites no cell: the cell container is the same
/// before and after, while the order changes (`TRAME-178`).
#[test]
fn a_sort_rewrites_no_cell() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["3", "1", "2"]);
    set(&mut state, 0, 1, "=A1*10");
    let before = cells(&state);
    sort(&mut state, (0, 2), 0, true);
    assert_eq!(read_col(&mut state, 0, 2, 80), vec!["1", "2", "3"]);
    assert_eq!(read_cell(&mut state, 2, 1), "30", "the formula went along");
    assert_eq!(cells(&state), before);
}

/// Two rows whose keys compare equal keep their order, ascending and
/// descending alike (`TRAME-180`).
#[test]
fn equal_keys_keep_their_order() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["1", "0", "1", "1"]);
    for (row, label) in ["x", "z", "y", "w"].iter().enumerate() {
        set(&mut state, row as u32, 1, label);
    }
    sort(&mut state, (0, 3), 0, true);
    assert_eq!(read_col(&mut state, 1, 3, 81), vec!["z", "x", "y", "w"]);
    sort(&mut state, (0, 3), 0, false);
    assert_eq!(read_col(&mut state, 1, 3, 82), vec!["x", "y", "w", "z"]);
}

/// A sort orders text whatever its case, and a small letter goes before its
/// capital when nothing else tells two rows apart (`TRAME-255`).
#[test]
fn a_sort_orders_text_whatever_its_case() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["b", "A", "C", "a"]);
    sort(&mut state, (0, 3), 0, true);
    assert_eq!(read_col(&mut state, 0, 3, 85), vec!["a", "A", "b", "C"]);
    // A second level still orders the rows of one town, whatever its case.
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["Paris", "paris", "Paris"]);
    for (row, amount) in ["2", "3", "1"].iter().enumerate() {
        set(&mut state, row as u32, 1, amount);
    }
    sort_by_both(&mut state, 2);
    assert_eq!(read_col(&mut state, 1, 2, 86), vec!["1", "2", "3"]);
}

/// `TRAME-441`: an accented name stands with its letter, in a sort by one
/// column, by two, and in the list of the filter. A lookup reads the sorted
/// column as ascending.
#[test]
fn a_sort_puts_an_accented_name_with_its_letter() {
    let names = ["zoe", "\u{c9}mile", "Eric", "12", "Emile", "eva"];
    let ordered = ["12", "Emile", "\u{c9}mile", "Eric", "eva", "zoe"];
    let mut state = TrameState::new();
    seed_col_a(&mut state, &names);
    let TrameEvent::ColumnValues { values, .. } = state.active_column_values().display.remove(0)
    else {
        panic!("the filter asked for its values");
    };
    assert_eq!(values, ordered);
    sort(&mut state, (0, 5), 0, true);
    assert_eq!(read_col(&mut state, 0, 5, 87), ordered);
    set(&mut state, 0, 2, "=MATCH(\"eva\",A1:A6,1)");
    assert_eq!(read_cell(&mut state, 0, 2), "5");

    let mut state = TrameState::new();
    seed_col_a(&mut state, &names);
    sort_by_both(&mut state, 5);
    assert_eq!(read_col(&mut state, 0, 5, 88), ordered);
}

/// Values of different types order by the type rank: numbers, then text,
/// then booleans, then errors, then blanks (`TRAME-111`).
#[test]
fn mixed_types_order_by_rank() {
    let mut state = TrameState::new();
    seed_col_a(
        &mut state,
        &["b", "=1=1", "", "2", "=1/0", "a", "1", "=1=2"],
    );
    sort(&mut state, (0, 7), 0, true);
    let got = read_col(&mut state, 0, 7, 83);
    assert_eq!(&got[..4], ["1", "2", "a", "b"]);
    // The case the grid shows a boolean in is not this rule's.
    let booleans: Vec<String> = got[4..6].iter().map(|s| s.to_uppercase()).collect();
    assert_eq!(booleans, ["FALSE", "TRUE"]);
    assert!(got[6].starts_with('#'), "the error comes before the blank");
    assert_eq!(got[7], "");
}

/// A descending sort reverses the whole comparison, so the blank orders
/// first (`TRAME-112`).
#[test]
fn a_descending_sort_puts_the_blank_first() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["2", "", "1", "3"]);
    sort(&mut state, (0, 3), 0, false);
    assert_eq!(read_col(&mut state, 0, 3, 84), vec!["", "3", "2", "1"]);
}

/// A hidden row takes part in the order: the 9 the filter hides goes to the
/// bottom of an ascending sort (`TRAME-114`).
#[test]
fn a_hidden_row_is_ordered_too() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["9", "1", "2"]);
    filter(
        &mut state,
        0,
        FilterKind::Condition {
            op: FilterOp::Lt,
            value: "5".to_owned(),
        },
    );
    assert!(is_filtered(&mut state, 0, 0));
    sort(&mut state, (0, 2), 0, true);
    assert_eq!(read_col(&mut state, 0, 2, 85), vec!["1", "2", "9"]);
    assert!(is_filtered(&mut state, 2, 0), "the hidden row moved down");
}

/// A sort over fewer than two sortable rows writes nothing and is not
/// acknowledged. The cases are one row, and two rows under a header
/// (`TRAME-185`).
#[test]
fn a_sort_of_fewer_than_two_rows_changes_nothing() {
    let mut state = TrameState::new();
    seed_col_a(&mut state, &["9", "1"]);
    let before = state.doc.len_ops();
    for (row_end, header) in [(0, HeaderRow::Absent), (1, HeaderRow::Present)] {
        let out = state.sort_rect(
            crate::CellRect::spanning(
                crate::CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
                crate::CellPos::new(Pos::<Row>::new(row_end), Pos::<Col>::new(0)),
            ),
            Len::<Col>::new(0),
            SortOrder::Ascending,
            header,
        );
        assert!(out.update.is_none(), "{row_end} {header:?}");
        assert!(
            !out.display
                .iter()
                .any(|e| matches!(e, TrameEvent::SortComplete)),
            "{row_end} {header:?}"
        );
        // `TRAME-435`: the user hears why.
        let why = crate::message::TrameRefusal::NothingToSort;
        assert!(
            matches!(&out.display[..], [TrameEvent::Error { refusal }] if *refusal == why),
            "{row_end} {header:?}"
        );
    }
    assert_eq!(state.doc.len_ops(), before);
    assert_eq!(read_col(&mut state, 0, 1, 86), vec!["9", "1"]);
}

/// `TRAME-316`: a cell set to clip stores the clip, the context panel reads
/// it back, the grid receives it, and a reload keeps it.
#[test]
fn a_cell_set_to_clip_keeps_its_clip() {
    use crate::message::Wrapping;
    let mut state = TrameState::new();
    state.enter_text(
        Pos::<Row>::new(0),
        Pos::<Col>::new(0),
        "a label wider than its column".to_owned(),
    );
    let out = state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            wrap: Some(Wrapping::Clip),
            ..StylePatch::default()
        },
    });
    assert!(
        out.display.iter().any(|e| matches!(
            e,
            TrameEvent::StyleApplied { style, .. } if style.wrap == Wrapping::Clip
        )),
        "the panel reads the clip back"
    );
    assert_eq!(read_display(&mut state, 0, 0).wrap, Wrapping::Clip);
    let mut reloaded = TrameState::new();
    reloaded
        .import_snapshot(&state.export_snapshot())
        .expect("a snapshot this build wrote reads back at the current schema");
    assert_eq!(read_display(&mut reloaded, 0, 0).wrap, Wrapping::Clip);
}
