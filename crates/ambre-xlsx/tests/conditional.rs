//! The conditional formats of a sheet through the xlsx writer and reader,
//! and the OpenDocument writer, which has no place for them
//! (`TRAME-IO-137`, `TRAME-IO-135`).

#![expect(
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::{Rgb, Validated, Weight};
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::conditional::{CellIs, Condition, ConditionalFormat, Highlight};
use ambre_xlsx::model::{CellStyle, Sheet, Workbook};
use ambre_xlsx::report::{Outcome, XlsxConstruct};

/// A sheet that holds one rule of each test the model keeps.
fn workbook() -> Workbook {
    let range = |text: &str| CellRange::parse(text).expect("a range");
    let red = Highlight {
        fg: Some(Rgb::from_bits(0x9c_00_06)),
        bg: Some(Rgb::from_bits(0xff_c7_ce)),
        weight: Weight::Regular,
    };
    let bold = Highlight {
        fg: None,
        bg: None,
        weight: Weight::Bold,
    };
    let rule = |priority, ranges: Vec<CellRange>, test, highlight| ConditionalFormat {
        ranges,
        priority,
        test,
        highlight,
    };
    let mut sheet = Sheet::named(Validated::parse("Data".to_owned()).expect("a sheet name"));
    sheet.conditional_formats = vec![
        rule(
            1,
            vec![range("A1:A10"), range("C1:C10")],
            Condition::Compare {
                op: CellIs::Greater,
                first: "5".into(),
                second: String::new(),
            },
            red,
        ),
        rule(
            2,
            vec![range("B1:B10")],
            Condition::Compare {
                op: CellIs::Between,
                first: "$D$1".into(),
                second: "\"z\"".into(),
            },
            bold,
        ),
        rule(
            3,
            vec![range("E1")],
            Condition::Contains("a \"b\" & c".into()),
            red,
        ),
        rule(
            4,
            vec![range("E2")],
            Condition::BeginsWith("ab".into()),
            bold,
        ),
        rule(
            5,
            vec![range("F1:F9")],
            Condition::Expression("$A1>F1".into()),
            red,
        ),
        rule(6, vec![range("G1")], Condition::Blank, red),
        rule(7, vec![range("G2")], Condition::NotBlank, red),
        rule(8, vec![range("G3")], Condition::Error, bold),
    ];
    Workbook {
        sheets: vec![sheet],
        styles: vec![CellStyle::default()],
    }
}

/// `TRAME-IO-137`: each conditional format reads back as the xlsx writer
/// wrote it, its style shared through one `dxf`, and both halves count it
/// as carried.
#[test]
fn a_conditional_format_reads_back_as_it_was_written() {
    let book = workbook();
    let written = ambre_xlsx::write(&book).expect("the workbook writes");
    let carried = |report: &ambre_xlsx::Report| {
        report
            .count(XlsxConstruct::ConditionalFormat, Outcome::Carried)
            .get()
    };
    assert_eq!(carried(&written.report), 8);
    let read = ambre_xlsx::read(&written.bytes).expect("the file reads back");
    assert_eq!(
        read.workbook.sheets[0].conditional_formats,
        book.sheets[0].conditional_formats
    );
    assert_eq!(carried(&read.report), 8);
}

/// `TRAME-IO-135`: an OpenDocument file holds no conditional format, so its
/// writer drops each one and counts it.
#[test]
fn an_ods_write_reports_each_conditional_format_dropped() {
    let written = ambre_xlsx::write_ods(&workbook()).expect("the workbook writes");
    assert_eq!(
        written
            .report
            .count(XlsxConstruct::ConditionalFormat, Outcome::Dropped)
            .get(),
        8
    );
}
