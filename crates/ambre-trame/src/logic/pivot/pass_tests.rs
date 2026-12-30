use super::super::settings::{Filter, Part, Share, Totals as Shown};
use super::super::table::{Look, PivotCell};
use super::*;
use crate::logic::formula::types::FormulaError;
use crate::logic::hash::HashSet;
use crate::message::SortOrder;

/// A source held as rows of values.
#[derive(Debug)]
struct Rows(Vec<Vec<CellValue>>);

impl Source for Rows {
    fn rows(&self) -> Len<SourceRow> {
        Len::of(self.0.len())
    }

    fn is_filled(&self, row: Pos<SourceRow>) -> bool {
        self.0[row.to_usize()]
            .iter()
            .any(|value| !matches!(value, CellValue::Empty))
    }

    fn value(&self, row: Pos<SourceRow>, column: Pos<SourceCol>) -> Option<Cow<'_, CellValue>> {
        self.0[row.to_usize()]
            .get(column.to_usize())
            .map(Cow::Borrowed)
    }
}

/// A cell typed as a user types it.
fn typed(text: &str) -> CellValue {
    match text {
        "" => CellValue::Empty,
        "#DIV/0!" => CellValue::Error(FormulaError::DivisionByZero),
        other => other
            .parse()
            .map_or_else(|_| CellValue::Text(other.to_owned()), CellValue::Number),
    }
}

/// Region, product and amount.
fn orders() -> Rows {
    source(&[
        "North Paint 1440",
        "South Wood 480",
        "North Lamps 630",
        "south Paint 1080",
        "East Wood 1800",
    ])
}

fn source(rows: &[&str]) -> Rows {
    Rows(
        rows.iter()
            .map(|row| row.split(' ').map(typed).collect())
            .collect(),
    )
}

fn field(column: u32) -> Field {
    Field {
        column: Pos::new(column),
        part: Part::Whole,
        order: SortOrder::Ascending,
    }
}

fn measure(column: u32, figure: Figure) -> Measure {
    Measure {
        column: Pos::new(column),
        figure,
        share: Share::Off,
    }
}

fn settings(rows: &[Field], columns: &[Field], measures: &[Measure]) -> Settings {
    Settings {
        rows: rows.to_vec().into(),
        columns: columns.to_vec().into(),
        measures: measures.to_vec().into(),
        ..Settings::default()
    }
}

/// The whole table, `step` rows of the source at a time.
fn table_by(source: &Rows, settings: Settings, step: u32) -> PivotTable {
    let mut pass = Pass::new(settings);
    while pass.step(source, Len::new(step)) == Progress::More {}
    pass.finish()
}

fn table(source: &Rows, settings: Settings) -> PivotTable {
    table_by(source, settings, 1_000)
}

/// The table as one text for each row, its cells between bars.
fn shown(table: &PivotTable) -> Vec<String> {
    let cell = |cell: PivotCell| match cell {
        PivotCell::Blank => String::new(),
        PivotCell::Title { column, .. } => format!("[{}]", column.get()),
        PivotCell::Figure(measure) => format!("{:?} [{}]", measure.figure, measure.column.get()),
        PivotCell::Label { label, .. } => label.value().to_display(),
        PivotCell::Total => "Total".to_owned(),
        PivotCell::Value { value, .. } => value.get().to_display(),
    };
    table
        .height()
        .span()
        .into_iter()
        .map(|row| {
            table
                .width()
                .span()
                .into_iter()
                .map(|column| cell(table.cell(row, column)))
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect()
}

/// `PIVOT-002`, `PIVOT-009`: each group sums its rows, over the ones inside it.
#[test]
fn rows_group_and_sum() {
    let table = table(
        &orders(),
        settings(&[field(0), field(1)], &[], &[measure(2, Figure::Sum)]),
    );
    assert_eq!(
        shown(&table),
        [
            "[0]|[1]|Sum [2]",
            "East||1800",
            "|Wood|1800",
            "North||2070",
            "|Lamps|630",
            "|Paint|1440",
            "South||1560",
            "|Paint|1080",
            "|Wood|480",
            "Total||5430",
        ]
    );
    let look = |row| table.look(Pos::new(row), Pos::new(2));
    assert_eq!(
        [look(0), look(1), look(2), look(9)],
        [Look::Header, Look::Strong, Look::Body, Look::Total]
    );
}

/// `PIVOT-009`: the columns group across, and the totals stand last.
#[test]
fn columns_group_and_a_missing_pair_is_blank() {
    let table = table(
        &orders(),
        settings(
            &[field(0)],
            &[field(1)],
            &[measure(2, Figure::Sum), measure(2, Figure::Count)],
        ),
    );
    assert_eq!(
        shown(&table),
        [
            "[1]|Lamps||Paint||Wood||Total|",
            "[0]|Sum [2]|Count [2]|Sum [2]|Count [2]|Sum [2]|Count [2]|Sum [2]|Count [2]",
            "East|||||1800|1|1800|1",
            "North|630|1|1440|1|||2070|2",
            "South|||1080|1|480|1|1560|2",
            "Total|630|1|2520|2|2280|2|5430|5",
        ]
    );
    assert_eq!(table.look(Pos::new(3), Pos::new(7)), Look::Strong);
}

/// `PIVOT-035`: one figure under a field of the columns has its name in the
/// corner, and several have theirs over each column. The first line of figures
/// stays where it is.
#[test]
fn a_table_of_one_figure_names_it_once() {
    let across = |columns: &[Field], measures: &[Measure]| {
        let asked = settings(&[field(0)], columns, measures);
        shown(&table(&source(&["a x k 1", "b x k 2"]), asked))
    };
    let (sum, count) = (measure(3, Figure::Sum), measure(3, Figure::Count));
    let one = across(&[field(1)], &[sum]);
    assert_eq!(
        one,
        ["Sum [3]|[1]|", "[0]|x|Total", "a|1|1", "b|2|2", "Total|3|3"]
    );
    let two = across(&[field(1)], &[sum, count]);
    assert_eq!(two[2], "a|1|1|1|1");
    let nested = across(&[field(1), field(2)], &[sum]);
    assert_eq!(
        nested,
        [
            "Sum [3]|[1]|[2]",
            "|x|Total",
            "[0]|k|",
            "a|1|1",
            "b|2|2",
            "Total|3|3"
        ]
    );
    // No column of figures stands under the title of the second field.
    let narrow = Settings {
        totals: Shown::Hidden,
        ..settings(&[field(0)], &[field(1), field(2)], &[sum])
    };
    assert_eq!(
        shown(&table(&source(&["a x k 1"]), narrow)),
        ["Sum [3]|[1]|[2]", "|x|", "[0]|k|", "a|1|"]
    );
    // With no field across, the name stands once already.
    assert_eq!(across(&[], &[sum])[0], "[0]|Sum [3]");
}

/// `PIVOT-009`, `PIVOT-010`: with no totals a share still reads the whole.
#[test]
fn hidden_totals_leave_the_groups_alone() {
    let hidden = Settings {
        totals: Shown::Hidden,
        ..settings(
            &[field(0), field(1)],
            &[],
            &[Measure {
                share: Share::OfTotal,
                ..measure(2, Figure::Sum)
            }],
        )
    };
    let rows = shown(&table(&source(&["a x 1", "a y 3"]), hidden));
    assert_eq!(rows, ["[0]|[1]|Sum [2]", "a||", "|x|0.25", "|y|0.75"]);
}

/// `PIVOT-011`: a filter names a label, not its spelling.
#[test]
fn a_filter_leaves_a_label_out_in_any_case() {
    let north = Filter {
        column: Pos::new(0),
        left_out: HashSet::from_iter([LabelKey::Text("north".into())]),
    };
    let kept = Settings {
        filters: vec![north],
        ..settings(&[field(0)], &[], &[measure(2, Figure::Sum)])
    };
    assert_eq!(
        shown(&table(&orders(), kept)),
        ["[0]|Sum [2]", "East|1800", "South|1560", "Total|3360"]
    );
}

/// `PIVOT-007`: a text stays out of a sum, and an error shows.
#[test]
fn a_text_among_the_numbers_is_named_and_an_error_shows() {
    let source = source(&["a x 1", "a x two", "b x #DIV/0!", "b x three", "c x "]);
    let asked = [
        measure(2, Figure::Sum),
        measure(2, Figure::Average),
        measure(2, Figure::Count),
    ];
    let table = table(&source, settings(&[field(0)], &[], &asked));
    assert_eq!(
        shown(&table),
        [
            "[0]|Sum [2]|Average [2]|Count [2]",
            "a|1|1|2",
            "b|#DIV/0!|#DIV/0!|2",
            "c|||",
            "Total|#DIV/0!|#DIV/0!|4",
        ]
    );
    assert_eq!(
        table.left_out(),
        Some(LeftOut {
            row: Pos::new(1),
            column: Pos::new(2),
            more: Len::new(1),
        })
    );
}

/// `PIVOT-008`: an empty row is no row of the source.
#[test]
fn an_empty_row_is_no_row_and_an_empty_label_is_one() {
    let mut source = source(&["a x 1", " x 2"]);
    source.0.insert(1, vec![CellValue::Empty; 3]);
    let table = table(
        &source,
        settings(&[field(0)], &[], &[measure(2, Figure::Sum)]),
    );
    assert_eq!(shown(&table), ["[0]|Sum [2]", "a|1", "|2", "Total|3"]);
}

/// `PIVOT-009`: a figure with no field is one total.
#[test]
fn no_setting_covers_nothing_and_a_figure_alone_covers_one_total() {
    let empty = table(&orders(), Settings::default());
    assert_eq!((empty.height(), empty.width()), (Len::ZERO, Len::ZERO));
    let ends = [measure(2, Figure::Smallest), measure(2, Figure::Largest)];
    let alone = table(&orders(), settings(&[], &[], &ends));
    assert_eq!(
        shown(&alone),
        ["|Smallest [2]|Largest [2]", "Total|480|1800"]
    );
}

// `proptest` does not build for wasm.
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use proptest::prelude::*;

    use super::super::super::table::TableCol;
    use super::*;
    use crate::logic::formula::functions::exact_sum;

    fn cell() -> impl Strategy<Value = CellValue> {
        prop_oneof![
            4 => (-1e6..1e6_f64).prop_map(CellValue::Number),
            2 => (0..4_i32).prop_map(|n| CellValue::Number(f64::from(n) / 10.0)),
            4 => prop::sample::select(vec!["a", "A", "É", "e", "1", ""])
                .prop_map(|text| CellValue::Text(text.to_owned())),
            1 => any::<bool>().prop_map(CellValue::Boolean),
            1 => Just(CellValue::Empty),
        ]
    }

    fn rows() -> impl Strategy<Value = Rows> {
        prop::collection::vec(prop::collection::vec(cell(), 3), 0..40).prop_map(Rows)
    }

    proptest! {
        /// `PIVOT-002`: each figure is the one a naive filter over the rows gives, and
        /// each row of the source falls in one inner group.
        #[test]
        fn a_group_sums_the_rows_a_filter_finds(source in rows(), step in 1..9_u32) {
            let asked = settings(
                &[field(0)],
                &[field(1)],
                &[measure(2, Figure::Sum), measure(2, Figure::Count)],
            );
            let table = table_by(&source, asked, step);
            let (rows, columns) = (table.height(), table.width());
            let last_row = rows.last().unwrap();
            let last_column = Pos::<TableCol>::new(columns.get() - 2);
            let label = |cell| match cell {
                PivotCell::Label { label, .. } => Some(label.key()),
                _ => None,
            };
            for row in Span::new(Pos::new(2), rows.as_end()) {
                for column in (1..columns.get()).step_by(2).map(Pos::<TableCol>::new) {
                    let down = label(table.cell(row, Pos::ZERO));
                    let across = label(table.cell(Pos::ZERO, column));
                    prop_assert_eq!(down.is_none(), row == last_row);
                    prop_assert_eq!(across.is_none(), column == last_column);
                    let in_group = |cells: &&Vec<CellValue>| {
                        let is = |at: usize, key: &Option<LabelKey>| {
                            key.as_ref()
                                .is_none_or(|key| *key == filter_key(Some(&cells[at])))
                        };
                        cells.iter().any(|cell| !matches!(cell, CellValue::Empty))
                            && is(0, &down)
                            && is(1, &across)
                    };
                    let cells: Vec<&CellValue> =
                        source.0.iter().filter(in_group).map(|cells| &cells[2]).collect();
                    let numbers: Vec<f64> = cells
                        .iter()
                        .filter_map(|cell| match cell {
                            CellValue::Number(n) => Some(*n),
                            _ => None,
                        })
                        .collect();
                    let filled = cells.iter().filter(|cell| !is_empty(cell)).count();
                    let value = |at: Pos<TableCol>| match table.cell(row, at) {
                        PivotCell::Value { value, .. } => match value.get() {
                            CellValue::Number(n) => Some(*n),
                            _ => None,
                        },
                        _ => None,
                    };
                    prop_assert_eq!(
                        value(column).map(f64::to_bits),
                        (!numbers.is_empty()).then(|| exact_sum(numbers).to_bits())
                    );
                    prop_assert_eq!(
                        value(column.next()),
                        (filled > 0).then_some(filled as f64)
                    );
                }
            }
        }

        /// `PIVOT-003`: the size of a step and the order of the rows change no figure and
        /// no order of the groups.
        #[test]
        fn neither_the_steps_nor_the_order_of_the_rows_show(source in rows(), step in 1..9_u32) {
            let asked = || settings(
                &[field(0), field(1)],
                &[],
                &[measure(2, Figure::Average)],
            );
            let one = shown(&table(&source, asked()));
            prop_assert_eq!(&one, &shown(&table_by(&source, asked(), step)));
            let mut turned = source;
            turned.0.reverse();
            // A label is spelled as its first row spells it.
            let folded = |rows: Vec<String>| -> Vec<String> {
                rows.into_iter().map(|row| row.to_lowercase()).collect()
            };
            prop_assert_eq!(folded(one), folded(shown(&table(&turned, asked()))));
        }
    }
}
