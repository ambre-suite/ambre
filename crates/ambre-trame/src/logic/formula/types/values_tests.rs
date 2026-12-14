use super::super::anchored::AxisId;
use super::super::anchored::RangeEndpoint;
use super::super::positional::ACTIVE_SHEET;
use super::*;
use crate::logic::document::columns::alpha_to_col;
use crate::logic::document::columns::col_to_alpha;

/// A cell's text, a string literal and the formula text a parse error
/// quotes are document content: each Debug form holds a length alone.
#[test]
fn debug_forms_print_the_length_of_document_text_alone() {
    let secret = || "salary".to_owned();
    let printed = [
        format!("{:?}", CellValue::Text(secret())),
        format!(
            "{:?}",
            Op::PushStr(crate::logic::formula::text::LiteralText::new(secret()))
        ),
        format!("{:?}", Expr::Literal(CellValue::Text(secret()))),
        format!("{:?}", ParseError::TrailingInput(secret())),
        format!("{:?}", ParseError::Near(secret())),
        format!("{:?}", FormulaError::ParseError(ParseError::Near(secret()))),
    ];
    for line in &printed {
        assert!(!line.contains("salary"), "{line}");
        assert!(line.contains("6 chars"), "{line}");
    }
}

#[test]
fn col_to_alpha_basics() {
    assert_eq!(col_to_alpha(Pos::<Col>::new(0)), "A");
    assert_eq!(col_to_alpha(Pos::<Col>::new(25)), "Z");
    assert_eq!(col_to_alpha(Pos::<Col>::new(26)), "AA");
    assert_eq!(col_to_alpha(Pos::<Col>::new(51)), "AZ");
    assert_eq!(col_to_alpha(Pos::<Col>::new(52)), "BA");
    assert_eq!(col_to_alpha(Pos::<Col>::new(701)), "ZZ");
}

#[test]
fn alpha_to_col_roundtrip() {
    for col in [0, 1, 25, 26, 51, 52, 100, 701] {
        let alpha = col_to_alpha(Pos::<Col>::new(col));
        assert_eq!(alpha_to_col(&alpha).unwrap(), Pos::<Col>::new(col));
    }
}

#[test]
fn alpha_to_col_invalid() {
    assert!(alpha_to_col("").is_err());
    assert!(alpha_to_col("a1").is_err());
    assert!(alpha_to_col("1").is_err());
}

#[test]
fn range_contains() {
    let r = RangeDep::new(
        Pos::<Row>::new(0),
        Pos::<Row>::new(9),
        Pos::<Col>::new(0),
        Pos::<Col>::new(4),
    );
    assert!(r.contains(CellRef::new(Pos::<Row>::new(0), Pos::<Col>::new(0))));
    assert!(r.contains(CellRef::new(Pos::<Row>::new(9), Pos::<Col>::new(4))));
    assert!(!r.contains(CellRef::new(Pos::<Row>::new(10), Pos::<Col>::new(0))));
    assert!(!r.contains(CellRef::new(Pos::<Row>::new(0), Pos::<Col>::new(5))));
}

#[test]
fn cell_value_display() {
    assert_eq!(CellValue::Number(42.0).to_display(), "42");
    assert_eq!(CellValue::Number(1.23).to_display(), "1.23");
    assert_eq!(CellValue::Text("hello".into()).to_display(), "hello");
    assert_eq!(CellValue::Boolean(true).to_display(), "true");
    assert_eq!(CellValue::Empty.to_display(), "");
    assert_eq!(
        CellValue::Error(FormulaError::DivisionByZero).to_display(),
        "#DIV/0!"
    );
    assert_eq!(
        CellValue::Error(FormulaError::ParseError(ParseError::Incomplete)).to_display(),
        "#PARSE!(incomplete input)"
    );
}

/// A function name reads upper-cased, and only an identifier is one.
#[test]
fn a_function_name_is_an_upper_cased_identifier() {
    assert_eq!(
        Validated::<FunctionName>::parse("sum").map(|n| n.to_string()),
        Ok("SUM".into())
    );
    assert_eq!(
        Validated::<FunctionName>::parse("_x1").map(|n| n.to_string()),
        Ok("_X1".into())
    );
    assert_eq!(
        Validated::<FunctionName>::parse("sum").map(|n| format!("{n:?}")),
        Ok("3 chars".into())
    );
    for bad in ["", "1A", "A-B", "\u{e9}t\u{e9}"] {
        assert_eq!(
            Validated::<FunctionName>::parse(bad),
            Err(NotAFunctionName),
            "{bad}"
        );
    }
}

/// Each parse failure reads the message the parser wrote as text before
/// it had a type of its own.
#[test]
fn a_parse_error_reads_its_message() {
    let cases = [
        (ParseError::Empty, "empty formula"),
        (ParseError::TooLong, "formula longer than 8192 characters"),
        (ParseError::TooDeep, "formula nested deeper than 64 levels"),
        (
            ParseError::TooManyOperators,
            "formula with more than 512 operators",
        ),
        (
            ParseError::TrailingInput(")".to_owned()),
            "unexpected trailing input: ')'",
        ),
        (ParseError::Near("+*".to_owned()), "parse error near '+*'"),
        (ParseError::Incomplete, "incomplete input"),
        (
            ParseError::UnknownSheet(SheetName::stored("Nope".to_owned())),
            "unknown sheet: Nope",
        ),
    ];
    for (error, message) in cases {
        assert_eq!(error.to_string(), message);
    }
}

// -- Engine uid range resolution -----------------------------------------

use crate::logic::document::Uid;
use crate::logic::formula::test_index::index_with;

fn row_uid(p: u32) -> Uid {
    Uid {
        peer: ambre_core::PeerId::new(1),
        counter: ambre_core::IdCounter::new(p),
    }
}
fn col_uid(p: u32) -> Uid {
    Uid {
        peer: ambre_core::PeerId::new(2),
        counter: ambre_core::IdCounter::new(p),
    }
}
fn bound_range(r0: u32, r1: u32, c0: u32, c1: u32) -> RangeId {
    RangeId {
        sheet: ACTIVE_SHEET,
        row_start: RangeEndpoint::Specific(AxisId::Bound(row_uid(r0))),
        row_end: RangeEndpoint::Specific(AxisId::Bound(row_uid(r1))),
        col_start: RangeEndpoint::Specific(AxisId::Bound(col_uid(c0))),
        col_end: RangeEndpoint::Specific(AxisId::Bound(col_uid(c1))),
    }
}

#[test]
fn range_id_resolves_bound_endpoints_to_positions() {
    let idx = index_with(10, 10);
    let r = bound_range(2, 5, 1, 3);
    assert_eq!(
        r.row_range(&idx),
        Some((Pos::<Row>::new(2), Pos::<Row>::new(5)))
    );
    assert_eq!(
        r.col_range(&idx),
        Some((Pos::<Col>::new(1), Pos::<Col>::new(3)))
    );
}

#[test]
fn range_id_virtual_endpoint_keeps_typed_position() {
    // A1:A1000 on a 10-row sheet: the far endpoint sits past the used range,
    // so it stays a virtual position rather than resolving to a uid.
    let idx = index_with(10, 1);
    let r = RangeId {
        sheet: ACTIVE_SHEET,
        row_start: RangeEndpoint::Specific(AxisId::Bound(row_uid(0))),
        row_end: RangeEndpoint::Specific(AxisId::Virtual(Pos::<Row>::new(999))),
        col_start: RangeEndpoint::Specific(AxisId::Bound(col_uid(0))),
        col_end: RangeEndpoint::Specific(AxisId::Bound(col_uid(0))),
    };
    assert_eq!(
        r.row_range(&idx),
        Some((Pos::<Row>::ZERO, Pos::<Row>::new(999)))
    );
}

#[test]
fn range_id_deleted_bound_endpoint_is_broken() {
    // An endpoint bound to a uid absent from the index (a deleted row) makes
    // the whole range resolve to None -> the VM yields #REF!.
    let idx = index_with(10, 10);
    let r = RangeId {
        sheet: ACTIVE_SHEET,
        row_start: RangeEndpoint::Specific(AxisId::Bound(row_uid(0))),
        row_end: RangeEndpoint::Specific(AxisId::Bound(row_uid(999))), // not materialized
        col_start: RangeEndpoint::Specific(AxisId::Bound(col_uid(0))),
        col_end: RangeEndpoint::Specific(AxisId::Bound(col_uid(0))),
    };
    assert_eq!(r.row_range(&idx), None);
}

#[test]
fn range_id_contains_only_bound_cells_inside_span() {
    let idx = index_with(10, 10);
    let r = bound_range(1, 3, 1, 2); // rows 1..=3, cols 1..=2
    assert!(r.contains(row_uid(2), col_uid(1), &idx));
    assert!(!r.contains(row_uid(0), col_uid(1), &idx), "row above span");
    assert!(
        !r.contains(row_uid(2), col_uid(3), &idx),
        "col right of span"
    );
    assert!(
        !r.contains(row_uid(999), col_uid(1), &idx),
        "deleted row not contained"
    );
}

#[test]
fn cell_value_as_number() {
    assert_eq!(CellValue::Number(3.0).as_number().unwrap(), 3.0);
    assert_eq!(CellValue::Text("5".into()).as_number().unwrap(), 5.0);
    assert_eq!(CellValue::Boolean(true).as_number().unwrap(), 1.0);
    assert_eq!(CellValue::Boolean(false).as_number().unwrap(), 0.0);
    assert_eq!(CellValue::Empty.as_number().unwrap(), 0.0);
    assert!(matches!(
        CellValue::Text("abc".into()).as_number(),
        Err(FormulaError::TypeError)
    ));
}
