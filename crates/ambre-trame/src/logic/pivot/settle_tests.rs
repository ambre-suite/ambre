use super::super::settings::{Field, Figure, Measure, Part, Share, SourceCol};
use super::super::source::Grows;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::test_index::{index_with, stored};
use crate::logic::formula::types::{CellId, CellValue, SingleSheetCtx};
use crate::message::SortOrder;

/// One sheet, its engine and its pivot tables.
struct Book {
    engine: FormulaEngine,
    indices: Indices,
    merges: HashMap<Pos<EngineSheet>, Vec<CellRect>>,
    tables: PivotTables,
    asked: Vec<Asked>,
}

impl std::fmt::Debug for Book {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Book").field("asked", &self.asked).finish()
    }
}

/// `A1` as a place.
fn at(name: &str) -> CellPos {
    let (letter, row) = name.split_at(1);
    let col = u32::from(letter.as_bytes()[0] - b'A');
    CellPos::new(Pos::new(row.parse::<u32>().unwrap() - 1), Pos::new(col))
}

fn rect(from: &str, to: &str) -> CellRect {
    CellRect::spanning(at(from), at(to))
}

impl Book {
    fn new() -> Self {
        let mut indices = Indices::default();
        indices.insert(ACTIVE_SHEET, index_with(20, 12));
        Self {
            engine: FormulaEngine::new(),
            indices,
            merges: HashMap::default(),
            tables: PivotTables::default(),
            asked: Vec::new(),
        }
    }

    /// The orders of three regions, from `A1`.
    fn orders() -> Self {
        let mut book = Self::new();
        let rows = [
            "Region Product Amount",
            "North Paint 100",
            "South Wood 40",
            "North Lamps 60",
        ];
        for (row, texts) in rows.iter().enumerate() {
            for (col, text) in texts.split(' ').enumerate() {
                let to = CellPos::new(Pos::from_usize(row), Pos::from_usize(col));
                book.write(to, text);
            }
        }
        book
    }

    fn id(&self, at: CellPos) -> CellId {
        let (row, col) = self.indices[&ACTIVE_SHEET].resolve(at).unwrap();
        CellId::bound(ACTIVE_SHEET, row, col)
    }

    fn write(&mut self, at: CellPos, text: &str) {
        let cell = self.id(at);
        self.engine
            .on_cell_changed(cell, stored(text), &self.indices, &SingleSheetCtx);
        self.engine.compute_all_dirty(&self.indices);
    }

    fn step(&mut self, rows: u32) -> Progress {
        let mut ground = Ground {
            engine: &mut self.engine,
            indices: &self.indices,
            merges: &self.merges,
        };
        self.tables
            .settle(&mut ground, self.asked.clone(), Len::new(rows))
    }

    fn settle(&mut self) {
        while self.step(1_000) == Progress::More {}
    }

    fn typed(&mut self, name: &str, text: &str) {
        self.write(at(name), text);
        self.settle();
    }

    /// The sum of `Amount` by `Region`, from `corner`.
    fn ask(&mut self, id: &str, corner: &str, source: CellRect) {
        self.asked.push(Asked {
            id: Id::from_text(id.to_owned()),
            sheet: ACTIVE_SHEET,
            corner: at(corner),
            source: Some(Range {
                sheet: ACTIVE_SHEET,
                rect: source,
                grows: Grows::Under,
            }),
            settings: by_region(),
        });
        self.settle();
    }

    fn value(&self, at: CellPos) -> CellValue {
        self.engine
            .evaluated_value(self.id(at))
            .or_else(|| self.engine.placed.at(ACTIVE_SHEET, at))
            .unwrap_or(CellValue::Empty)
    }

    fn text(&self, name: &str) -> String {
        self.value(at(name)).to_display()
    }

    /// The texts of the rows of `rect`.
    fn shown(&self, rect: CellRect) -> Vec<String> {
        rect.rows()
            .into_iter()
            .map(|row| {
                rect.cols()
                    .into_iter()
                    .map(|col| self.value(CellPos::new(row, col)).to_display())
                    .collect::<Vec<_>>()
                    .join("|")
            })
            .collect()
    }

    fn standing(&self, table: usize) -> Standing {
        self.tables.iter().nth(table).unwrap().standing()
    }
}

fn field(column: u32) -> Field {
    Field {
        column: Pos::<SourceCol>::new(column),
        part: Part::Whole,
        order: SortOrder::Ascending,
    }
}

fn sum(column: u32) -> Measure {
    Measure {
        column: Pos::<SourceCol>::new(column),
        figure: Figure::Sum,
        share: Share::Off,
    }
}

fn by_region() -> Settings {
    Settings {
        rows: vec![field(0)].into(),
        measures: vec![sum(2)].into(),
        ..Settings::default()
    }
}

/// The cells of a table read as stored ones, and an
/// edit of the source reaches every formula that reads a figure.
#[test]
fn a_formula_reads_a_figure_and_follows_the_source() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.typed("H1", "=F2*2");
    book.typed("H2", "=SUM(F2:F3)");
    book.typed("H3", "=H1+1");
    assert_eq!(
        book.shown(rect("E1", "F4")),
        ["Region|Sum of Amount", "North|160", "South|40", "Total|200"]
    );
    assert_eq!(book.shown(rect("H1", "H3")), ["320", "200", "321"]);

    book.typed("C2", "1000");
    assert_eq!(book.shown(rect("H1", "H3")), ["2120", "1100", "2121"]);
    book.typed("C1", "Sales");
    assert_eq!(book.text("F1"), "Sum of Sales");
}

/// A range of whole columns reads a table past the last line.
#[test]
fn a_whole_column_reads_a_table_past_the_last_line() {
    let mut book = Book::orders();
    book.indices.insert(ACTIVE_SHEET, index_with(4, 12));
    book.ask("p", "E3", rect("A1", "C4"));
    book.typed("H1", "=SUM(F:F)");
    assert_eq!(book.text("H1"), "400");
}

/// `PIVOT-013`: a filled cell stops the table, which names it and comes back.
#[test]
fn a_filled_cell_stops_the_table_and_nothing_is_lost() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.typed("H1", "=F2");
    book.typed("F3", "mine");
    assert_eq!(book.standing(0), Standing::Blocked(at("F3")));
    assert_eq!(book.shown(rect("E1", "F3")), ["#SPILL!|", "|", "|mine"]);
    assert_eq!(book.text("H1"), "");
    book.typed("F3", "");
    assert_eq!(book.standing(0), Standing::Over(rect("E1", "F4")));
    assert_eq!(book.text("H1"), "160");

    // A label that comes makes the table grow over a note.
    book.typed("E5", "note");
    book.typed("A3", "West");
    book.typed("A4", "East");
    assert_eq!(book.standing(0), Standing::Blocked(at("E5")));
    book.typed("E5", "");
    assert_eq!(book.standing(0), Standing::Over(rect("E1", "F5")));
}

/// `PIVOT-013`: a merged block stops the table, one of empty cells too.
#[test]
fn a_merged_block_stops_the_table() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.merges.insert(ACTIVE_SHEET, vec![rect("F2", "G2")]);
    book.settle();
    assert_eq!(book.standing(0), Standing::Blocked(at("F2")));
    book.merges.clear();
    book.settle();
    assert_eq!(book.standing(0), Standing::Over(rect("E1", "F4")));
}

/// `PIVOT-013`: of two tables that meet, the smaller id keeps its cells.
#[test]
fn of_two_tables_that_meet_the_smaller_id_stays() {
    let mut book = Book::orders();
    book.ask("q", "E1", rect("A1", "C4"));
    book.ask("p", "F3", rect("A1", "C4"));
    assert_eq!(book.standing(0), Standing::Over(rect("F3", "G6")));
    assert_eq!(book.standing(1), Standing::Blocked(at("F3")));
    book.asked
        .retain(|table| table.id == Id::from_text("q".to_owned()));
    book.settle();
    assert_eq!(book.standing(0), Standing::Over(rect("E1", "F4")));
    book.asked.clear();
    book.settle();
    assert_eq!(book.text("E1"), "");
}

/// `PIVOT-015`: each row filled just under the source counts, up to the first
/// empty one.
#[test]
fn a_row_typed_under_the_source_counts() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.typed("A5", "South");
    book.typed("C5", "5");
    assert_eq!(book.text("F3"), "45");
    book.typed("A7", "South");
    book.typed("C7", "1000");
    assert_eq!(book.text("F3"), "45");
    book.typed("A6", "East");
    assert_eq!(
        book.shown(rect("E2", "F4")),
        ["East|", "North|160", "South|1045"]
    );
}

/// `PIVOT-016`: a sum typed under the source leaves the figures as they were.
#[test]
fn a_total_typed_under_the_source_is_no_row() {
    for total in [
        "=SUM(C2:C4)",
        "=SUM(C1:C4)",
        "=SUBTOTAL(9,C2:C4)",
        "=C2+C3",
        "=SUM(A:C)",
    ] {
        let mut book = Book::orders();
        book.ask("p", "E1", rect("A1", "C4"));
        let before = book.shown(rect("E1", "F6"));
        // In the last column, but for the one that would read itself.
        let to = if total == "=SUM(A:C)" { "B5" } else { "C5" };
        book.typed(to, total);
        assert_eq!(book.shown(rect("E1", "F6")), before, "{total}");
    }
}

/// `PIVOT-016`: a row whose formula reads its own row counts.
#[test]
fn a_row_that_reads_its_own_cells_counts() {
    let mut book = Book::orders();
    book.typed("D1", "Paid");
    for row in 2..=4 {
        book.typed(&format!("D{row}"), &format!("=C{row}*2"));
    }
    book.ask("p", "F1", rect("A1", "D4"));
    book.typed("A5", "South");
    book.typed("C5", "5");
    book.typed("D5", "=B5*C5");
    assert_eq!(book.text("G3"), "45");
    // A running balance, and a share of the whole column.
    book.typed("D5", "=D4+C5");
    assert_eq!(book.text("G3"), "45");
    book.typed("D5", "=C5/SUM(C:C)");
    assert_eq!(book.text("G3"), "45");
}

/// `PIVOT-014`: a table whose source reads one of its figures shows the
/// circular error, whichever came first.
#[test]
fn a_table_that_reads_itself_shows_the_circular_error() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.typed("C2", "=F3");
    assert_eq!(book.standing(0), Standing::Circular);
    assert_eq!(book.shown(rect("E1", "F2")), ["#CIRCULAR!|", "|"]);
    book.typed("C2", "7");
    assert_eq!(book.shown(rect("E2", "F3")), ["North|67", "South|40"]);
}

/// `PIVOT-014`: a column of the source no setting reads can show a share of a
/// figure, with no loop.
#[test]
fn a_column_no_setting_reads_makes_no_loop() {
    let mut book = Book::orders();
    book.typed("D1", "Share");
    book.ask("p", "F1", rect("A1", "D4"));
    book.typed("D2", "=C2/G2");
    assert_eq!(book.standing(0), Standing::Over(rect("F1", "G4")));
    assert_eq!(book.text("D2"), "0.625");
    book.typed("C2", "60");
    assert_eq!(book.text("D2"), "0.5");
}

/// `PIVOT-014`: a table left of its source only could reach it, and stands.
#[test]
fn a_table_left_of_its_source_stands() {
    let mut book = Book::new();
    for (name, text) in [("D1", "Region"), ("E1", "x"), ("F1", "Amount")] {
        book.typed(name, text);
    }
    for (name, text) in [("D2", "North"), ("F2", "3"), ("D3", "South"), ("F3", "4")] {
        book.typed(name, text);
    }
    book.ask("p", "A1", rect("D1", "F3"));
    assert_eq!(
        book.shown(rect("A2", "B4")),
        ["North|3", "South|4", "Total|7"]
    );
    book.typed("F2", "=B3");
    assert_eq!(book.standing(0), Standing::Circular);
}

/// A long source is read a slice at a time, and the old figures
/// stay until the pass ends. An edit of the source starts the pass again.
#[test]
fn a_long_source_keeps_its_old_figures_until_the_pass_ends() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.write(at("C2"), "500");
    assert_eq!(book.step(2), Progress::More);
    assert!(book.tables.is_pending());
    assert_eq!(book.text("F2"), "160");
    // An edit elsewhere leaves the pass alone.
    book.write(at("H9"), "1");
    assert_eq!(book.step(1), Progress::Done);
    assert_eq!(book.text("F2"), "560");

    book.write(at("C2"), "1");
    assert_eq!(book.step(2), Progress::More);
    book.write(at("C2"), "2");
    assert_eq!(book.step(2), Progress::More);
    assert_eq!(book.step(2), Progress::Done);
    assert_eq!(book.text("F2"), "62");
}

/// The engine starts again when the reader changes sheet. The old figures
/// show at once.
#[test]
fn a_new_start_of_the_engine_keeps_the_old_figures() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    let cells: Vec<(CellPos, String)> = rect("A1", "C4")
        .cells()
        .map(|at| (at, book.value(at).to_display()))
        .collect();
    book.engine.reset();
    for (at, text) in cells {
        book.write(at, &text);
    }
    assert_eq!(book.step(1), Progress::More);
    assert_eq!(book.text("F2"), "160");
    book.settle();
    assert_eq!(book.text("F2"), "160");
}

/// A range that is gone, and a table with nothing asked of it.
#[test]
fn a_table_with_no_source_says_so() {
    let mut book = Book::orders();
    book.ask("p", "E1", rect("A1", "C4"));
    book.asked[0].source = None;
    book.settle();
    assert_eq!(book.shown(rect("E1", "F2")), ["#REF!|", "|"]);
    book.asked[0].settings = Settings::default();
    book.settle();
    assert_eq!(book.standing(0), Standing::Nowhere);
    assert_eq!(book.text("E1"), "");
}

/// Host-only: `proptest`'s `wait-timeout` does not build for wasm32.
#[cfg(not(target_arch = "wasm32"))]
mod properties {
    use proptest::prelude::*;

    use super::*;

    fn text() -> impl Strategy<Value = String> {
        prop_oneof![
            3 => Just(String::new()),
            4 => prop::sample::select(vec!["a", "b", "B", "é"]).prop_map(str::to_owned),
            4 => (0..9_u32).prop_map(|n| n.to_string()),
            4 => prop::sample::select(vec![
                "=B2", "=E3", "=H4+1", "=SUM(E2:F6)", "=SUM(F:F)", "=SUM(B2:B4)", "=B5*2",
                "=IF(E2>3,1,2)", "=A1/0", "=H1",
            ])
            .prop_map(str::to_owned),
        ]
    }

    fn cell() -> impl Strategy<Value = CellPos> {
        (0..8_u32, 0..9_u32).prop_map(|(row, col)| CellPos::new(Pos::new(row), Pos::new(col)))
    }

    fn table() -> impl Strategy<Value = Asked> {
        let settings = (0..3_u32, 0..3_u32, any::<bool>(), any::<bool>()).prop_map(
            |(rows, measure, across, totals)| Settings {
                rows: vec![field(rows)].into(),
                columns: if across { vec![field(1)] } else { Vec::new() }.into(),
                measures: vec![sum(measure)].into(),
                filters: Vec::new(),
                totals: if totals {
                    crate::logic::pivot::settings::Totals::Shown
                } else {
                    crate::logic::pivot::settings::Totals::Hidden
                },
            },
        );
        let source =
            (0..2_u32, 0..6_u32, 1..4_u32, any::<bool>()).prop_map(|(row, col, height, grows)| {
                let from = CellPos::new(Pos::new(row), Pos::new(col));
                let to = CellPos::new(Pos::new(row + height), Pos::new(col + 2));
                Range {
                    sheet: ACTIVE_SHEET,
                    rect: CellRect::spanning(from, to),
                    grows: if grows { Grows::Under } else { Grows::No },
                }
            });
        (
            prop::sample::select(vec!["p", "q", "r"]),
            cell(),
            source,
            settings,
        )
            .prop_map(|(id, corner, source, settings)| Asked {
                id: Id::from_text(id.to_owned()),
                sheet: ACTIVE_SHEET,
                corner,
                source: Some(source),
                settings,
            })
    }

    #[derive(Debug, Clone)]
    enum Edit {
        Write(CellPos, String),
        Ask(Asked),
        Drop(usize),
    }

    fn edit() -> impl Strategy<Value = Edit> {
        prop_oneof![
            6 => (cell(), text()).prop_map(|(at, text)| Edit::Write(at, text)),
            2 => table().prop_map(Edit::Ask),
            1 => (0..3_usize).prop_map(Edit::Drop),
        ]
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: 400, ..ProptestConfig::default() })]

        /// `PIVOT-003`, `PIVOT-014`: a list of edits leaves the figures of a
        /// workbook opened on the last one. What the tables read and how the
        /// passes were sliced change nothing.
        #[test]
        fn the_figures_depend_on_the_document_alone(
            edits in prop::collection::vec((edit(), 1..6_u32), 1..24),
        ) {
            let mut book = Book::new();
            let mut texts: HashMap<CellPos, String> = HashMap::default();
            for (edit, slice) in edits {
                match edit {
                    Edit::Write(at, text) => {
                        book.write(at, &text);
                        texts.insert(at, text);
                    }
                    Edit::Ask(asked) => {
                        book.asked.retain(|held| held.id != asked.id);
                        book.asked.push(asked);
                    }
                    Edit::Drop(at) => {
                        if at < book.asked.len() {
                            book.asked.remove(at);
                        }
                    }
                }
                let _ = book.step(slice);
            }
            book.settle();

            let mut opened = Book::new();
            for (at, text) in &texts {
                opened.write(*at, text);
            }
            opened.asked = book.asked.clone();
            opened.settle();

            let standings = |book: &Book| -> Vec<Standing> {
                book.tables.iter().map(Worked::standing).collect()
            };
            prop_assert_eq!(standings(&book), standings(&opened));
            let all = rect("A1", "L20");
            prop_assert_eq!(book.shown(all), opened.shown(all));
        }
    }
}
