//! The pivot tables of a file LibreOffice opened and saved again. It works out
//! the tables this codec wrote, and this codec reads the ones it writes.

#![expect(
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::index::Pos;
use ambre_core::{Payload, Validated};
use ambre_xlsx::cellref::{CellRange, CellRef};
use ambre_xlsx::model::{Cell, CellStyle, Content, Sheet, StyleId, Value, Workbook};
use ambre_xlsx::pivot::{
    FileFigure, FilePivot, FileSource, Grown, LabelOrder, PivotField, PivotLabel, PivotOrigin,
    PivotPart, PivotTotals, PivotValue, Shares,
};

const SALES: [(&str, &str, &str); 7] = [
    ("Region", "Product", "Amount"),
    ("North", "Tea", "10"),
    ("South", "Tea", "20"),
    ("North", "Milk", "5"),
    ("South", "Milk", "7"),
    ("North", "Tea", "1"),
    ("East", "Milk", "100"),
];

fn range(text: &str) -> CellRange {
    CellRange::parse(text).expect("a range")
}

fn field(column: u32, order: LabelOrder) -> PivotField {
    PivotField {
        column: Pos::new(column),
        part: PivotPart::Whole,
        order,
    }
}

fn table(shown: &str, share: Shares) -> FilePivot {
    FilePivot {
        shown: range(shown),
        source: FileSource {
            sheet: "Data".to_owned(),
            range: range("A1:C7"),
            counted: range("A1:C7"),
            grown: Grown::No,
        },
        rows: vec![field(0, LabelOrder::Descending)],
        across: Vec::new(),
        values: vec![PivotValue {
            column: Pos::new(2),
            figure: FileFigure::Sum,
            share,
            title: "Sales & more".to_owned(),
        }],
        left_out: Vec::new(),
        totals: PivotTotals::Shown,
        origin: PivotOrigin::Ambre,
        styled: Vec::new(),
    }
}

/// Three tables: one crossed, one filtered, and one of two fields. No cell
/// holds a figure, so each figure read back comes from LibreOffice.
fn sample() -> Workbook {
    let sheet = |name: &str| Sheet::named(Validated::parse(name).expect("a name"));
    let mut data = sheet("Data");
    for (row, (region, product, amount)) in SALES.into_iter().enumerate() {
        for (col, text) in [region, product, amount].into_iter().enumerate() {
            let value = text
                .parse()
                .map_or_else(|_| Value::Text(text.to_owned()), Value::Number);
            data.cells.push(Cell {
                at: CellRef {
                    row: Pos::from_usize(row),
                    col: Pos::from_usize(col),
                },
                content: Content::Value(value),
                style: StyleId::DEFAULT,
            });
        }
    }
    let mut crossed = table("B4:E9", Shares::OfTotal);
    crossed.across = vec![field(1, LabelOrder::Ascending)];
    let mut filtered = table("B4:C7", Shares::Off);
    filtered.left_out = vec![(Pos::new(1), PivotLabel::Text("Milk".to_owned()))];
    let mut nested = table("B4:D13", Shares::Off);
    nested.rows = vec![
        field(0, LabelOrder::Ascending),
        field(1, LabelOrder::Ascending),
    ];
    let mut sheets = vec![data];
    for (name, pivot) in [
        ("Crossed", crossed),
        ("Filtered", filtered),
        ("Nested", nested),
    ] {
        let mut on = sheet(name);
        on.pivots.push(pivot);
        sheets.push(on);
    }
    Workbook {
        sheets,
        styles: vec![CellStyle::default()],
        media: ambre_xlsx::picture::Media::new(),
    }
}

/// Write the files LibreOffice saves again into `pivots_resaved`, when
/// `AMBRE_PIVOTS_SAMPLE` names where. A run without it writes nothing.
#[test]
fn the_pivot_sample_writes_where_asked() {
    if let Ok(path) = std::env::var("AMBRE_PIVOTS_SAMPLE") {
        let write = |extension: &str, written: Result<ambre_xlsx::Exported, _>| {
            let bytes = written.expect("a file").bytes;
            std::fs::write(format!("{path}.{extension}"), bytes.as_bytes()).expect("a place");
        };
        write("xlsx", ambre_xlsx::write(&sample()));
        write("ods", ambre_xlsx::write_ods(&sample()));
    }
}

fn number(sheet: &Sheet, at: &str) -> f64 {
    let at = CellRef::parse(at).expect("a cell");
    let cell = sheet.cells.iter().find(|cell| cell.at == at);
    match cell.map(|cell| &cell.content) {
        Some(Content::Value(Value::Number(n))) => *n,
        _ => f64::NAN,
    }
}

#[test]
fn libreoffice_works_out_the_tables_ambre_writes() {
    // LibreOffice opened the Excel file, whose tables hold no
    // figure, and saved what it worked out.
    let file = include_bytes!("fixtures/generated/pivots_resaved.xlsx");
    let read = ambre_xlsx::read(&Payload::new(file.to_vec())).expect("a workbook");
    let sheets = &read.workbook.sheets;
    let share = number(&sheets[1], "C6") * 143.0;
    assert!((share - 7.0).abs() < 1e-9, "the milk of the south: {share}");
    assert_eq!(number(&sheets[2], "C7").to_bits(), 31f64.to_bits());
    assert_eq!(number(&sheets[3], "D9").to_bits(), 11f64.to_bits());
}

#[test]
fn the_tables_libreoffice_writes_read_as_the_ones_it_opened() {
    // No part of Ambre is left in either file.
    let excel = include_bytes!("fixtures/generated/pivots_resaved.xlsx");
    let calc = include_bytes!("fixtures/generated/pivots_resaved.ods");
    // The Excel export of LibreOffice writes a share as its plain figure.
    for (read, share) in [
        (
            ambre_xlsx::read(&Payload::new(excel.to_vec())),
            Some(Shares::Off),
        ),
        (ambre_xlsx::read_ods(&Payload::new(calc.to_vec())), None),
    ] {
        let read = read.expect("a workbook").workbook;
        for (theirs, ours) in read.sheets.iter().zip(&sample().sheets).skip(1) {
            let mut ours = ours.pivots.clone();
            ours[0].origin = PivotOrigin::Elsewhere;
            ours[0].values[0].share = share.unwrap_or(ours[0].values[0].share);
            assert_eq!(theirs.pivots, ours, "{}", theirs.name.as_str());
        }
    }
}
