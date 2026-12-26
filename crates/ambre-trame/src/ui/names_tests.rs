use super::*;
use crate::message::NamePlace;

pub fn sheet(text: &str) -> Id<Sheet> {
    Id::<Sheet>::from_text(text.to_owned())
}

pub fn name(text: &str) -> Validated<DefinedName> {
    typed_name(text).expect("a name")
}

/// `TOTAL` on C2:C8 of `s0`, `RATE` on B1 of `s1`, and `GONE`, whose cells
/// are deleted.
pub fn listed() -> NameList {
    let entry = |text: &str, on: &str, cells: &str| NameEntry {
        name: name(text),
        reference: match on {
            "s0" => cells.to_owned(),
            _ => format!("Rates!{cells}"),
        },
        place: Some(NamePlace {
            sheet: sheet(on),
            range: typed_range(cells).expect("a range"),
        }),
    };
    NameList {
        names: vec![
            NameEntry {
                name: name("GONE"),
                reference: String::new(),
                place: None,
            },
            entry("RATE", "s1", "B1"),
            entry("TOTAL", "s0", "C2:C8"),
        ]
        .into(),
        uses: None,
    }
}

/// `TRAME-UI-311`: the box reads the name of the cells selected, on their own
/// sheet alone, and the reference of any other cells.
#[test]
fn the_box_reads_the_name_of_the_selection() {
    let names = listed();
    assert_eq!(names.label(&sheet("s0"), "C2:C8"), "TOTAL");
    assert_eq!(names.label(&sheet("s0"), "C2:C7"), "C2:C7");
    assert_eq!(names.label(&sheet("s0"), "B1"), "B1");
    assert_eq!(names.label(&sheet("s1"), "B1"), "RATE");
}

/// `TRAME-UI-233`: a selection meets a name by one cell, on its sheet.
#[test]
fn a_selection_meets_a_name_by_one_cell() {
    let names = listed();
    let at = |text| typed_range(text).expect("a range");
    assert!(names.meets(&sheet("s0"), at("A8:C9")));
    assert!(!names.meets(&sheet("s0"), at("B1")));
    assert!(names.meets(&sheet("s1"), at("B1")));
}

/// `TRAME-UI-312`: a word a formula reads as something else is no name.
#[test]
fn a_reference_and_a_boolean_are_no_names() {
    for text in ["A1", "true", "FALSE", "two words", "2nd", "", "é"] {
        assert_eq!(typed_name(text), None, "{text}");
    }
    for text in ["TOTAL", "_x", "Q1_2026", "TRUEVALUE", "rate"] {
        assert!(typed_name(text).is_some(), "{text}");
    }
}
