//! The unit tests of the completion of a formula.

use super::*;

/// The names offered at the end of `formula`.
fn offered(formula: &str) -> Vec<&'static str> {
    let caret = Pos::<Byte>::from_usize(formula.len());
    offers_at(formula, caret)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.name)
        .collect()
}

/// `TRAME-UI-057`: the letters after a sign offer the functions they start,
/// whatever their capitals. A name typed whole stands first.
#[test]
fn a_typed_name_offers_the_functions_it_starts() {
    assert_eq!(offered("=SU")[..3], ["SUM", "SUMIF", "SUMIFS"]);
    assert_eq!(offered("=su"), offered("=SU"));
    assert_eq!(offered("=1+av"), ["AVERAGE", "AVERAGEIF", "AVERAGEIFS"]);
    assert_eq!(offered("=SUM(A1, countif")[0], "COUNTIF");
    assert_eq!(offered("=LOG10"), ["LOG10"]);
}

/// `TRAME-UI-371`: the list holds six functions at most.
#[test]
fn a_list_offers_six_functions_at_most() {
    assert_eq!(offered("=S").len(), 6);
}

/// `TRAME-UI-057`: a text, a string, a number, a reference and a word that no
/// function starts offer nothing.
#[test]
fn nothing_is_offered_where_no_function_starts() {
    for formula in [
        "SU",
        "=",
        "=\"SU",
        "=12",
        "=A1",
        "=SUM(A1)S",
        "=B2+$S",
        "=ZZ",
    ] {
        assert_eq!(offered(formula), Vec::<&str>::new(), "{formula}");
    }
    let inside = Pos::<Byte>::from_usize(2);
    assert_eq!(offers_at("=SUM", inside), None, "inside a word");
}

/// `TRAME-UI-372`: a function taken gives its capitals and its parenthesis,
/// and doubles no parenthesis already there.
#[test]
fn a_function_taken_opens_its_parenthesis_once() {
    let sum = function_named("SUM").expect("a function");
    let take = |formula: &str, caret: usize| {
        let caret = Pos::<Byte>::from_usize(caret);
        let (span, text) = taking(formula, caret, sum).expect("a name is typed");
        let mut out = formula.to_owned();
        out.replace_range(span.to_usize_range(), &text);
        out
    };
    assert_eq!(take("=1+su", 5), "=1+SUM(");
    assert_eq!(take("=su(A1)", 3), "=SUM(A1)");
}

/// `TRAME-UI-373`: the caret in a call names its function and its argument. A
/// call inside another one speaks for itself.
#[test]
fn the_call_around_the_caret_names_its_argument() {
    let call = |formula: &str| {
        let caret = Pos::<Byte>::from_usize(formula.len());
        call_at(formula, caret).map(|(f, at)| (f.name, at.get()))
    };
    assert_eq!(call("=SUMIF(A1:A5,"), Some(("SUMIF", 1)));
    assert_eq!(call("=IF(SUM(A1,A2),"), Some(("IF", 1)));
    assert_eq!(call("=IF((1+2"), Some(("IF", 0)));
    assert_eq!(call("=IF(A1=\"a,b\","), Some(("IF", 1)));
    assert_eq!(call("=SUM(A1)"), None);
    assert_eq!(call("=NOFUNCTION(A1"), None);
    let on = |args, at| {
        let parts = arguments(args, Pos::new(at));
        parts
            .into_iter()
            .find(|(_, on)| *on == AtCaret::Here)
            .map(|(part, _)| part)
    };
    assert_eq!(on("range, test, [values]", 1).as_deref(), Some("test"));
    assert_eq!(on("values, ...", 7).as_deref(), Some("..."));
    assert_eq!(on("range, test", 2), None);
}
