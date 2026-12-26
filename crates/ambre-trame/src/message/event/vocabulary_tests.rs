use super::super::stats::CellFloat;
use super::*;
use crate::message::CellText;
use ambre_core::Bounded;

/// `SETTINGS-051`: a refusal of Trame shows in the interface language of
/// the page, its count included.
#[test]
fn a_refusal_reads_the_interface_language() {
    let cells = ambre_core::Count::new(3);
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let last = TrameRefusal::LastSheet.to_string();
    let beyond = TrameRefusal::BeyondCap(cells).to_string();
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(last, "un classeur doit garder au moins une feuille");
    assert!(beyond.starts_with("3 cellule(s)"), "{beyond}");
    assert_eq!(
        TrameRefusal::LastSheet.to_string(),
        "a workbook must keep at least one sheet"
    );
}

fn numbers(values: &[f64]) -> Vec<Bounded<CellFloat>> {
    values.iter().map(|&v| number(v)).collect()
}

fn number(value: f64) -> Bounded<CellFloat> {
    Bounded::new(value).expect("a finite number")
}

/// A display cell's `Debug` form holds the length of its text and of its
/// raw text, and none of either.
#[test]
fn a_display_cell_prints_the_length_of_its_text_alone() {
    let cell = DisplayCell {
        text: "4200".to_owned(),
        raw: "=SALARY*12".to_owned(),
        ..DisplayCell::default()
    };
    let printed = format!("{cell:?}");
    assert!(
        printed.contains("text: 4 chars, raw: 10 chars"),
        "{printed}"
    );
    assert!(!printed.contains("4200") && !printed.contains("SALARY"));
}

/// Every command, event and rule that holds a text the author typed prints
/// its length in `Debug`, and none of the text.
#[test]
fn an_authored_text_prints_its_length_alone() {
    use super::super::super::{
        CellFormat, ClipboardCell, ClipboardPayload, CondFormatKind, FilterKind, FilterOp,
        SourceForm, TrameCommand, ValidationKind,
    };
    let secret = "Q3 layoffs".to_owned();
    let at = (Pos::<Row>::ZERO, Pos::<Col>::ZERO);
    let payload = ClipboardPayload {
        cells: vec![ClipboardCell {
            raw: secret.clone(),
            ..ClipboardCell::default()
        }],
        ..ClipboardPayload::default()
    };
    let printed = [
        format!(
            "{:?}",
            TrameCommand::SetCellText {
                row: at.0,
                col: at.1,
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameCommand::FillCellEdit {
                session: ambre_bus::Token::FIRST,
                cells: vec![CellPos::new(at.0, at.1)],
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameCommand::SetCellsBatch {
                cells: vec![(CellPos::new(at.0, at.1), secret.clone())],
            }
        ),
        format!(
            "{:?}",
            TrameCommand::PasteText {
                text: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameCommand::ReplaceAll {
                query: None,
                replacement: secret.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameCommand::PasteRange {
                target_row: at.0,
                target_col: at.1,
                payload: payload.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameCommand::PasteCut {
                ticket: ambre_bus::CopyTicket::FIRST,
                target: ambre_bus::CellPos::ORIGIN,
                payload: payload.clone(),
            }
        ),
        format!(
            "{:?}",
            TrameEvent::Clipboard(ambre_bus::CopyTicket::FIRST, payload)
        ),
        format!(
            "{:?}",
            TrameEvent::ColumnValues {
                col: at.1,
                values: vec![secret.clone()],
            }
        ),
        format!(
            "{:?}",
            TrameEvent::ProtectionViolationWarning {
                row: at.0,
                col: at.1,
                from_user_id: Id::<User>::mint(),
                description: secret.clone(),
            }
        ),
        format!("{:?}", CondFormatKind::Contains(secret.clone())),
        format!(
            "{:?}",
            CondFormatKind::Formula(CellText::<SourceForm>::new(secret.clone()))
        ),
        format!("{:?}", ValidationKind::Regex(secret.clone())),
        format!("{:?}", ValidationKind::List(vec![secret.clone()])),
        format!("{:?}", FilterKind::Values(vec![secret.clone()])),
        format!(
            "{:?}",
            FilterKind::Condition {
                op: FilterOp::Eq,
                value: secret.clone(),
            }
        ),
        format!("{:?}", CellFormat::Custom(secret.clone())),
        format!(
            "{:?}",
            TrameEvent::Error {
                refusal: TrameRefusal::UnknownSheet(SheetName::new(&secret).unwrap()),
            }
        ),
    ];
    for line in printed {
        assert!(line.contains("10 chars"), "{line}");
        assert!(!line.contains("Q3 layoffs"), "{line}");
    }
    assert_eq!(format!("{:?}", CellFormat::Date), "Date");
}

/// Totals exist only over at least one number, and the average is the sum
/// over the count.
#[test]
fn numeric_totals_need_a_number_and_average_over_their_count() {
    assert_eq!(NumericStats::of_all(&[], Some(number(0.0))), None);
    let totals = NumericStats::of_all(&numbers(&[10.0, -4.0, 6.0]), Some(number(12.0)))
        .expect("three numbers");
    assert_eq!(totals.count().get(), 3);
    assert_eq!(totals.sum().map(Bounded::get), Some(12.0));
    assert_eq!(totals.avg().map(Bounded::get), Some(4.0));
    assert_eq!((totals.min().get(), totals.max().get()), (-4.0, 10.0));
}

/// A cell number is finite: NaN and both infinities are refused, the
/// refusal echoes the value, and both finite extremes are admitted.
#[test]
fn a_cell_number_refuses_a_value_that_is_not_finite() {
    let get = |v: f64| Bounded::<CellFloat>::try_new(v).map(Bounded::get);
    assert_eq!(get(-0.5), Ok(-0.5));
    assert_eq!(get(f64::MAX), Ok(f64::MAX));
    assert_eq!(get(f64::MIN), Ok(f64::MIN));
    assert_eq!(get(f64::MIN_POSITIVE), Ok(f64::MIN_POSITIVE));
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(Bounded::<CellFloat>::new(value), None);
        let refused = Bounded::<CellFloat>::try_new(value).expect_err("not finite");
        assert_eq!(refused.refused().to_bits(), value.to_bits());
    }
    let refused = Bounded::<CellFloat>::try_new(f64::INFINITY).expect_err("not finite");
    assert_eq!(refused.to_string(), "inf is not a finite number");
    let refused = Bounded::<CellFloat>::try_new(f64::NEG_INFINITY).expect_err("not finite");
    assert_eq!(refused.to_string(), "-inf is not a finite number");
    assert_eq!(format!("{:?}", number(1.5)), "CellNumber(1.5)");
    assert_eq!(number(1.5).to_string(), "1.5");
}

/// A sum past the largest finite number is an overflow, never an
/// infinity, and so is its average. The extremes stay exact
/// (`TRAME-UI-179`).
#[test]
fn an_overflowed_sum_leaves_no_average_and_exact_extremes() {
    let totals =
        NumericStats::of_all(&numbers(&[f64::MAX, f64::MAX, -f64::MAX]), None).expect("numbers");
    assert_eq!(totals.sum(), None);
    assert_eq!(totals.avg(), None);
    assert_eq!(totals.count().get(), 3);
    assert_eq!(
        (totals.min().get(), totals.max().get()),
        (-f64::MAX, f64::MAX)
    );
}
