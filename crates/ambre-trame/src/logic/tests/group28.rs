// ambre-trame/src/logic/tests/group28.rs
// TrameState unit tests (group 28).
//
// A number is rounded one way wherever it shows (`TRAME-395`, `TRAME-396`):
// half away from zero, on the decimal a reader sees.

use super::*;
use crate::message::{CellFormat, Decimals, StylePatch, TrameExport};
use ambre_core::Bounded;

/// A value, a count of decimals, and the text both must give.
const ROUNDED: [(&str, u8, &str); 14] = [
    ("1234.5", 0, "1235"),
    ("-1234.5", 0, "-1235"),
    ("0.5", 0, "1"),
    ("2.5", 0, "3"),
    ("2.675", 2, "2.68"),
    ("-2.675", 2, "-2.68"),
    ("1.005", 2, "1.01"),
    ("8.345", 2, "8.35"),
    ("9.995", 2, "10.00"),
    ("0.05", 1, "0.1"),
    ("0.04", 1, "0.0"),
    ("-0.4", 0, "0"),
    ("1e21", 0, "1000000000000000000000"),
    ("1234567890123456", 0, "1234567890123456"),
];

/// A sheet whose A1 holds `text` in `format` with `places` decimals.
fn formatted(text: &str, format: CellFormat, places: u8) -> TrameState {
    let mut state = TrameState::new();
    state.handle_command(TrameCommand::SetCellText {
        row: Pos::<Row>::ZERO,
        col: Pos::<Col>::ZERO,
        text: text.to_owned(),
    });
    state.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            format: Some(format),
            decimals: Some(Bounded::<Decimals>::new(places)),
            ..Default::default()
        },
    });
    state
}

fn shown(text: &str, format: CellFormat, places: u8) -> String {
    read_display(&mut formatted(text, format, places), 0, 0).text
}

/// `TRAME-395`: a Number cell shows a half away from zero.
#[test]
fn a_number_rounds_a_half_away_from_zero() {
    for (value, places, text) in ROUNDED {
        assert_eq!(shown(value, CellFormat::Number, places), text, "{value}");
    }
}

/// `TRAME-396`: ROUND, TEXT and the display give one number.
#[test]
fn the_functions_round_as_the_display_does() {
    for (value, places, text) in ROUNDED {
        let pattern = match places {
            0 => "0".to_owned(),
            n => format!("0.{}", "0".repeat(usize::from(n))),
        };
        // A formula reads no exponent in a number.
        let value = value.replace("1e21", "1000000000000000000000");
        for formula in [
            format!("=ROUND({value},{places})"),
            format!("=TEXT({value},\"{pattern}\")"),
        ] {
            assert_eq!(
                shown(&formula, CellFormat::Number, places),
                text,
                "{formula}"
            );
        }
        assert_eq!(
            shown(&value, CellFormat::Custom(pattern), 0),
            text,
            "the pattern of {value}"
        );
    }
}

/// `TRAME-395`: a percentage, a currency and an exponent round the same way.
/// A value a formula computed rounds on its fifteen digits, as in Excel.
#[test]
fn each_family_and_a_computed_value_round_the_same_way() {
    let percent = |text| shown(text, CellFormat::Percent, 0);
    assert_eq!(percent("0.285"), "29%");
    assert_eq!(percent("0.145"), "15%");
    assert_eq!(percent("-0.125"), "-13%");
    assert_eq!(shown("0.07", CellFormat::Percent, 15), "7.000000000000000%");
    assert!(shown("2.675", CellFormat::Currency, 2).contains("2.68"));
    assert_eq!(shown("12500", CellFormat::Scientific, 0), "1e4");
    assert_eq!(shown("125000", CellFormat::Scientific, 1), "1.3e5");
    assert_eq!(shown("9.96", CellFormat::Scientific, 1), "1.0e1");
    // The binary product is a hair under 1.265.
    assert_eq!(shown("=1.1*1.15", CellFormat::Number, 2), "1.27");
}

/// `TRAME-396`: ROUNDUP, ROUNDDOWN and TRUNC read the same decimal.
#[test]
fn a_directed_rounding_reads_the_same_decimal() {
    for (formula, text) in [
        ("=TRUNC(4.35,2)", "4.35"),
        ("=ROUNDDOWN(4.35,2)", "4.35"),
        ("=ROUNDUP(1.1,1)", "1.1"),
        ("=ROUNDUP(4.35*100,0)", "435"),
        ("=ROUNDUP(-2.341,2)", "-2.35"),
        ("=TRUNC(-2.349,2)", "-2.34"),
        ("=ROUND(1250,-2)", "1300"),
        ("=ROUND(50,-2)", "100"),
        ("=ROUND(49,-2)", "0"),
        ("=ROUND(5,-4)", "0"),
        ("=ROUNDUP(5,-4)", "10000"),
        ("=ROUND(1.5,400)", "1.5"),
        ("=ROUNDUP(5,-400)", "#NUM!"),
        ("=ROUND(0,2)", "0"),
    ] {
        assert_eq!(shown(formula, CellFormat::General, 0), text, "{formula}");
    }
}

/// `TRAME-395`: the CSV export writes the rounding the cell shows.
#[test]
fn the_csv_export_rounds_as_the_cell_does() {
    let mut state = formatted("2.675", CellFormat::Number, 2);
    let out = state.convert(TrameCommand::export(TrameExport::Csv {
        sheet_id: None,
        delimiter: None,
        range: None,
    }));
    assert_eq!(String::from_utf8(export_bytes(&out)).unwrap(), "2.68\n");
}
