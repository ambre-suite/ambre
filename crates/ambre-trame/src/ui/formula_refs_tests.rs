//! The unit tests of the references of an edited formula.

use super::*;

/// `TRAME-UI-366`: one reference, one colour. The same cells keep theirs
/// whatever the `$` marks and the case, and the seventh takes the first.
#[test]
fn a_reference_keeps_one_colour() {
    let inks = |text: &str| -> Vec<RefInk> { shown_refs(text).iter().map(|r| r.ink).collect() };
    assert_eq!(
        inks("=A1+B2*$A$1+a1"),
        [RefInk::First, RefInk::Second, RefInk::First, RefInk::First]
    );
    assert_eq!(inks("=A1+Rates!A1"), [RefInk::First, RefInk::Second]);
    let seven = inks("=A1+A2+A3+A4+A5+A6+A7");
    assert_eq!(seven.last(), Some(&RefInk::First));
    assert_eq!(inks("A1+B2"), []);
    // A string half typed keeps the colours before it, and `A1` in it is text.
    assert_eq!(inks("=B2&\"A1"), [RefInk::First]);
}

/// `TRAME-UI-366`: the bar draws the text whole, cut where a colour changes.
#[test]
fn the_ink_of_the_bar_holds_the_whole_text() {
    let cut = inked("=SUM(é, 'Bob''s'!B2:$C$4)*2");
    let text: String = cut.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(text, "=SUM(é, 'Bob''s'!B2:$C$4)*2");
    let coloured: Vec<&str> = cut
        .iter()
        .filter(|(_, ink)| ink.is_some())
        .map(|(text, _)| text.as_str())
        .collect();
    assert_eq!(coloured, ["'Bob''s'!B2:$C$4"]);
}

/// `TRAME-UI-362`: a reference written again keeps its `$` marks, on each
/// corner and each axis.
#[test]
fn a_reference_is_spelled_with_its_marks() {
    for text in [
        "B2", "$B2", "B$2", "$B$2", "A1:$B$2", "$A1:B$2", "B:$C", "$2:5",
    ] {
        let found = shown_refs(&format!("={text}"));
        let Some(found) = found.first() else {
            panic!("{text} is a reference");
        };
        assert_eq!(spell(found.cells, found.marks), text);
    }
    // A cell that grows into a range gives its marks to both corners.
    let one = shown_refs("=$B2");
    let grown = typed_range("B2:C4").zip(one.first().map(|r| r.marks));
    assert_eq!(
        grown.map(|(cells, marks)| spell(cells, marks)).as_deref(),
        Some("$B2:$C4")
    );
}

/// `TRAME-UI-361`: a name that is no plain word goes between quotes, and the
/// frame of the reference is found under it again.
#[test]
fn a_reference_names_its_sheet() {
    for (name, prefix) in [
        ("Rates", "Rates!"),
        ("Q3 sales", "'Q3 sales'!"),
        ("Bob's", "'Bob''s'!"),
        ("2026", "'2026'!"),
        ("Été", "'Été'!"),
    ] {
        assert_eq!(sheet_prefix(name), prefix);
        let found = shown_refs(&format!("={prefix}B2"));
        let Some(found) = found.first() else {
            panic!("{prefix}B2 is a reference");
        };
        assert!(found.reads(name, SheetShown::Elsewhere), "{name}");
        assert!(!found.reads("Home", SheetShown::Home), "{name}");
    }
    let plain = shown_refs("=B2");
    assert!(
        plain
            .iter()
            .all(|r| r.reads("Home", SheetShown::Home) && !r.reads("Rates", SheetShown::Elsewhere))
    );
}
