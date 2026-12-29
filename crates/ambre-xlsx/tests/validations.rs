//! The data validations of a sheet through the xlsx writer and reader, and
//! the OpenDocument writer, which has no place for them (`TRAME-IO-118`,
//! `TRAME-IO-120`).

#![expect(
    clippy::expect_used,
    reason = "a test asserts by panicking (ARCH-028 holds outside the tests)"
)]

use ambre_core::Validated;
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::model::{CellStyle, Sheet, Workbook};
use ambre_xlsx::report::{Outcome, XlsxConstruct};
use ambre_xlsx::rules::{CompareOp, Comparison, DataValidation, ErrorStyle, ValidationRule};

/// A sheet that holds one rule of each kind the model keeps.
fn workbook() -> Workbook {
    let range = |text: &str| CellRange::parse(text).expect("a range");
    let cmp = |op, first, second| Comparison { op, first, second };
    let mut sheet = Sheet::named(Validated::parse("Data".to_owned()).expect("a sheet name"));
    sheet.validations = vec![
        DataValidation {
            ranges: vec![range("A1:A10"), range("C1:C10")],
            rule: ValidationRule::List(vec!["yes".into(), "no".into()]),
            on_invalid: ErrorStyle::Stop,
            message: "Answer yes or no & mean it".into(),
        },
        DataValidation {
            ranges: vec![range("B2")],
            rule: ValidationRule::Whole(cmp(CompareOp::Between, 1.0, 9.0)),
            on_invalid: ErrorStyle::Warning,
            message: String::new(),
        },
        DataValidation {
            ranges: vec![range("D1:D1048576")],
            rule: ValidationRule::Decimal(cmp(CompareOp::Greater, 0.5, 0.5)),
            on_invalid: ErrorStyle::Information,
            message: String::new(),
        },
        DataValidation {
            ranges: vec![range("E1:F2")],
            rule: ValidationRule::TextLength(cmp(CompareOp::LessOrEqual, 8.0, 8.0)),
            on_invalid: ErrorStyle::Stop,
            message: String::new(),
        },
        DataValidation {
            ranges: vec![range("G1:G9")],
            rule: ValidationRule::Date(cmp(CompareOp::GreaterOrEqual, 46_023.0, 46_023.0)),
            on_invalid: ErrorStyle::Warning,
            message: String::new(),
        },
        DataValidation {
            ranges: vec![range("H1:H9")],
            rule: ValidationRule::ListRef("'It''s & co'!$A$1:$A$3".into()),
            on_invalid: ErrorStyle::Stop,
            message: String::new(),
        },
    ];
    Workbook {
        sheets: vec![sheet],
        styles: vec![CellStyle::default()],
        media: ambre_xlsx::picture::Media::new(),
    }
}

/// `TRAME-IO-118`: each data validation reads back as the xlsx writer wrote
/// it, and both halves count it as carried.
#[test]
fn a_data_validation_reads_back_as_it_was_written() {
    let book = workbook();
    let written = ambre_xlsx::write(&book).expect("the workbook writes");
    let carried = |report: &ambre_xlsx::Report| {
        report
            .count(XlsxConstruct::DataValidation, Outcome::Carried)
            .get()
    };
    assert_eq!(carried(&written.report), 6);
    let read = ambre_xlsx::read(&written.bytes).expect("the file reads back");
    assert_eq!(
        read.workbook.sheets[0].validations,
        book.sheets[0].validations
    );
    assert_eq!(carried(&read.report), 6);
}

/// `TRAME-IO-120`: an OpenDocument file holds no data validation, so its
/// writer drops each one and counts it.
#[test]
fn an_ods_write_reports_each_data_validation_dropped() {
    let written = ambre_xlsx::write_ods(&workbook()).expect("the workbook writes");
    assert_eq!(
        written
            .report
            .count(XlsxConstruct::DataValidation, Outcome::Dropped)
            .get(),
        6
    );
}
