//! The tests of the pivot tables of a file. They cover the part of Ambre,
//! the form of each format, and the tables each of them leaves to its figures.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::index::Pos;
use ambre_core::{Payload, Validated};

use super::*;
use crate::cellref::{CellRange, CellRef};
use crate::model::{
    Cell, CellStyle, Content, Decimals, NumberFormat, Sheet, SheetName, StyleId, Value,
};
use crate::report::{Outcome, XlsxConstruct};
use crate::{Exported, Imported, Workbook};

/// The rows the tables read.
const SALES: [(&str, &str, f64); 6] = [
    ("North", "Tea", 10.0),
    ("South", "Tea", 20.0),
    ("North", "Milk", 5.0),
    ("South", "Milk", 7.0),
    ("North", "Tea", 1.0),
    ("East", "Milk", 100.0),
];

fn at(text: &str) -> CellRef {
    CellRef::parse(text).expect("a cell")
}

pub(crate) fn range(text: &str) -> CellRange {
    CellRange::parse(text).expect("a range")
}

fn text(at: CellRef, text: &str) -> Cell {
    Cell {
        at,
        content: Content::Value(Value::Text(text.to_owned())),
        style: StyleId::DEFAULT,
    }
}

fn field(column: u32) -> PivotField {
    PivotField {
        column: Pos::new(column),
        part: PivotPart::Whole,
        order: LabelOrder::Ascending,
    }
}

fn value(figure: FileFigure, title: &str) -> PivotValue {
    PivotValue {
        column: Pos::new(2),
        figure,
        share: Shares::Off,
        title: title.to_owned(),
    }
}

/// The sum of the amounts by region, at `B4:C8` of its own sheet.
pub(crate) fn by_region() -> FilePivot {
    FilePivot {
        shown: range("B4:C8"),
        source: FileSource {
            sheet: "Data".to_owned(),
            range: range("A1:C7"),
            counted: range("A1:C7"),
            grown: Grown::No,
        },
        rows: vec![field(0)],
        across: Vec::new(),
        values: vec![value(FileFigure::Sum, "Sum of Amount")],
        left_out: Vec::new(),
        totals: PivotTotals::Shown,
        origin: PivotOrigin::Ambre,
        styled: Vec::new(),
    }
}

/// A workbook of the sales and of one table.
pub(crate) fn book(pivot: FilePivot) -> Workbook {
    let sheet = |name: &str| Sheet::named(Validated::<SheetName>::parse(name).expect("a name"));
    let mut data = sheet("Data");
    for (column, title) in ["Region", "Product", "Amount"].into_iter().enumerate() {
        data.cells.push(text(
            CellRef {
                row: Pos::new(0),
                col: Pos::from_usize(column),
            },
            title,
        ));
    }
    for (row, (region, product, amount)) in SALES.into_iter().enumerate() {
        let on = |col| CellRef {
            row: Pos::from_usize(row + 1),
            col: Pos::new(col),
        };
        data.cells.push(text(on(0), region));
        data.cells.push(text(on(1), product));
        data.cells.push(Cell {
            at: on(2),
            content: Content::Value(Value::Number(amount)),
            style: StyleId::DEFAULT,
        });
    }
    let mut table = sheet("Table");
    table.pivots.push(pivot);
    Workbook {
        sheets: vec![data, table],
        styles: vec![CellStyle::default()],
        media: ambre_core::index::IdxVec::new(),
    }
}

/// One entry of the package, as its text.
fn entry(file: &Exported, name: &str) -> Option<String> {
    let mut package = crate::opc::Package::open(file.bytes.as_bytes()).ok()?;
    let part = package.part(&crate::opc::PartName::new(name)?).ok()??;
    String::from_utf8(part.as_bytes().to_vec()).ok()
}

pub(crate) fn counted(report: &crate::Report, outcome: Outcome) -> u32 {
    report
        .entries()
        .iter()
        .filter(|e| e.construct == XlsxConstruct::PivotTable && e.outcome == outcome)
        .map(|e| e.count.get())
        .sum()
}

fn table_of(read: &Imported) -> &FilePivot {
    read.workbook.sheets[1].pivots.first().expect("a table")
}

/// The table another program would read in the Excel form of `pivot`.
fn native(pivot: &FilePivot) -> Option<FilePivot> {
    let workbook = book(pivot.clone());
    let groups = Groups::of(&workbook, &workbook.sheets[1].cells, pivot)?;
    let parse = |xml: Payload<crate::opc::PartBytes>| {
        crate::xml::parse_tree(xml.as_bytes()).expect("a part")
    };
    super::read::table_of(
        &parse(super::write::table_xml(pivot, &groups, "1").finish()),
        &parse(super::write::cache_xml(pivot, &groups).finish()),
    )
}

/// A table with every setting the part of Ambre holds.
fn with_all_settings() -> FilePivot {
    let mut pivot = by_region();
    pivot.source.grown = Grown::Under;
    pivot.rows = vec![PivotField {
        column: Pos::new(0),
        part: PivotPart::Quarter,
        order: LabelOrder::Descending,
    }];
    pivot.across = vec![field(1)];
    pivot.values[0].share = Shares::OfTotal;
    pivot.totals = PivotTotals::Hidden;
    pivot.left_out = vec![
        (Pos::new(0), PivotLabel::Text("a <b> & \"c\"".to_owned())),
        (Pos::new(1), PivotLabel::Number(0.1)),
        (Pos::new(1), PivotLabel::Boolean(true)),
        (Pos::new(1), PivotLabel::Error("#N/A".to_owned())),
        (Pos::new(2), PivotLabel::Empty),
    ];
    pivot.styled = vec![OwnStyle {
        at: at("B5"),
        added: vec![Added::Bold, Added::Line],
    }];
    pivot
}

#[test]
fn the_part_of_ambre_keeps_every_setting() {
    // Both files hold the table whole.
    let pivot = with_all_settings();
    for (written, read) in [
        (
            crate::write(&book(pivot.clone())),
            crate::read as fn(&_) -> _,
        ),
        (crate::write_ods(&book(pivot.clone())), crate::read_ods),
    ] {
        let written = written.expect("a file");
        let read: Imported = read(&written.bytes).expect("a workbook");
        assert_eq!(table_of(&read), &pivot);
        // The parts of a date make no table of another program.
        assert_eq!(counted(&written.report, Outcome::Approximated), 1);
    }
}

#[test]
fn an_excel_file_holds_a_table_excel_works_out_again() {
    let written = crate::write(&book(by_region())).expect("a file");
    assert_eq!(counted(&written.report, Outcome::Carried), 1);
    let cache = entry(&written, "xl/pivotCache/pivotCacheDefinition1.xml").expect("a source");
    assert!(cache.contains("refreshOnLoad=\"1\""));
    assert!(cache.contains("<worksheetSource ref=\"A1:C7\" sheet=\"Data\"/>"));
    let table = entry(&written, "xl/pivotTables/pivotTable1.xml").expect("a table");
    assert!(table.contains("ref=\"B4:C8\""));
    let main = entry(&written, "xl/workbook.xml").expect("a workbook");
    assert!(main.contains("<pivotCaches><pivotCache cacheId=\"1\""));
}

#[test]
fn the_excel_form_reads_back_as_the_same_table() {
    let mut cases = vec![by_region()];
    let mut two = by_region();
    two.shown = range("B4:D8");
    two.values
        .push(value(FileFigure::Average, "Average of Amount"));
    cases.push(two);
    let mut crossed = by_region();
    crossed.shown = range("B4:E9");
    crossed.across = vec![field(1)];
    crossed.rows[0].order = LabelOrder::Descending;
    crossed.values[0].share = Shares::OfTotal;
    cases.push(crossed);
    let mut without = by_region();
    without.shown = range("B4:C6");
    without.totals = PivotTotals::Hidden;
    without.left_out = vec![(Pos::new(0), PivotLabel::Text("East".to_owned()))];
    cases.push(without);
    let mut nested = by_region();
    nested.shown = range("B4:D13");
    nested.rows = vec![field(0), field(1)];
    cases.push(nested);
    for mut pivot in cases {
        let read = native(&pivot).expect("a table Excel lays out");
        pivot.origin = PivotOrigin::Elsewhere;
        assert_eq!(read, pivot);
    }
}

#[test]
fn a_table_excel_would_lay_out_another_way_leaves_as_its_figures() {
    let mut dates = by_region();
    dates.rows[0].part = PivotPart::Month;
    let mut bare = by_region();
    bare.rows.clear();
    let mut stopped = by_region();
    stopped.shown = range("B4");
    let mut twice = by_region();
    twice.values[0].title = "Amount".to_owned();
    let mut lost = by_region();
    lost.source.sheet = "Gone".to_owned();
    for pivot in [dates, bare, stopped, twice, lost] {
        let written = crate::write(&book(pivot)).expect("a file");
        assert_eq!(counted(&written.report, Outcome::Approximated), 1);
        assert!(entry(&written, "xl/pivotTables/pivotTable1.xml").is_none());
        assert!(entry(&written, "ambre/pivots.xml").is_some());
    }
}

#[test]
fn a_filter_that_groups_nothing_needs_free_lines_over_the_table() {
    let mut pivot = by_region();
    pivot.left_out = vec![(Pos::new(1), PivotLabel::Text("Milk".to_owned()))];
    pivot.shown = range("B4:C7");
    let mut workbook = book(pivot.clone());
    let written = crate::write(&workbook).expect("a file");
    assert_eq!(counted(&written.report, Outcome::Carried), 1);
    let read = native(&pivot).expect("a table");
    assert_eq!(read.left_out, pivot.left_out);
    // A text of the user stands where Excel would put the filter.
    workbook.sheets[1]
        .cells
        .push(text(at("B2"), "Sales of the year"));
    let written = crate::write(&workbook).expect("a file");
    assert_eq!(counted(&written.report, Outcome::Approximated), 1);
}

#[test]
fn a_table_over_its_own_style_gives_it_back() {
    // The bold of the title comes from the table, the format from the user.
    let mut pivot = by_region();
    pivot.styled = vec![OwnStyle {
        at: at("B4"),
        added: vec![Added::Bold],
    }];
    let mut workbook = book(pivot);
    workbook.styles.push(CellStyle {
        weight: ambre_core::Weight::Bold,
        format: NumberFormat::Percent(
            ambre_core::Bounded::<Decimals>::new(1).expect("one place"),
            ambre_core::Grouping::Ungrouped,
        ),
        ..CellStyle::default()
    });
    let mut title = text(at("B4"), "Region");
    title.style = StyleId::at(Pos::new(1));
    workbook.sheets[1].cells = vec![title, text(at("B5"), "East")];
    let mut report = crate::Report::default();
    let held = crate::book::book_of(&workbook, &mut report);
    let sheet = &held.sheets[1];
    assert_eq!(sheet.pivots[0].figures.len(), 2);
    let [kept] = sheet.cells.as_slice() else {
        panic!("one cell keeps its style");
    };
    let style: crate::book::TrameStyle =
        postcard::from_bytes(held.styles[kept.style.slot().to_usize()].as_bytes())
            .expect("a style");
    assert_eq!(style.bold, ambre_core::Weight::Regular);
    assert_eq!(style.style.format, crate::book::TrameFormat::Percent);
}
