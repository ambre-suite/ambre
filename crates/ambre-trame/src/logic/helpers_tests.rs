use super::*;
use crate::logic::formula::types::FormulaError;
use std::cmp::Ordering;

/// One value of every kind the comparator meets, a NaN among the numbers.
fn sample() -> Vec<CellValue> {
    vec![
        CellValue::Number(f64::NAN),
        CellValue::Number(1.0),
        CellValue::Number(2.0),
        CellValue::Number(f64::NEG_INFINITY),
        CellValue::Text("a".into()),
        CellValue::Text("A".into()),
        CellValue::Text("b".into()),
        CellValue::Text("B".into()),
        CellValue::Boolean(false),
        CellValue::Boolean(true),
        CellValue::Error(FormulaError::NumError),
        CellValue::Error(FormulaError::BrokenRef),
        CellValue::Empty,
    ]
}

#[test]
fn comparator_is_a_total_order_with_nan() {
    let values = sample();
    for a in &values {
        for b in &values {
            assert_eq!(
                compare_cell_values(a, b),
                compare_cell_values(b, a).reverse(),
                "antisymmetry: {a:?} {b:?}"
            );
            for c in &values {
                let ab = compare_cell_values(a, b);
                let bc = compare_cell_values(b, c);
                if ab != Ordering::Greater && bc != Ordering::Greater {
                    assert_ne!(
                        compare_cell_values(a, c),
                        Ordering::Greater,
                        "transitivity: {a:?} {b:?} {c:?}"
                    );
                }
            }
        }
    }
    // A NaN orders after every number, beside the errors.
    assert_eq!(
        compare_cell_values(&CellValue::Number(f64::NAN), &CellValue::Number(2.0)),
        Ordering::Greater
    );
}
