use super::super::parser::parse_formula;
use super::*;

/// Parse, render, and assert the round-trip yields the expected canonical text.
fn roundtrip(src: &str) -> String {
    render(&parse_formula(src).unwrap())
}

#[test]
fn precedence_minimal_parens() {
    assert_eq!(roundtrip("2+3*4"), "2+3*4");
    assert_eq!(roundtrip("(2+3)*4"), "(2+3)*4");
    assert_eq!(roundtrip("2*3+4"), "2*3+4");
    assert_eq!(roundtrip("2-(3-4)"), "2-(3-4)");
    assert_eq!(roundtrip("2-3-4"), "2-3-4");
}

#[test]
fn pow_left_associative() {
    assert_eq!(roundtrip("2^3^2"), "2^3^2");
    assert_eq!(roundtrip("(2^3)^2"), "2^3^2");
    assert_eq!(roundtrip("2^(3^2)"), "2^(3^2)");
}

#[test]
fn refs_and_ranges() {
    assert_eq!(roundtrip("A1"), "A1");
    assert_eq!(roundtrip("SUM(A1:B10)"), "SUM(A1:B10)");
    assert_eq!(
        roundtrip("IF(A1>0,\"yes\",\"no\")"),
        "IF(A1>0,\"yes\",\"no\")"
    );
}

#[test]
fn whole_lines_render_as_typed() {
    assert_eq!(roundtrip("SUM(A:C)"), "SUM(A:C)");
    assert_eq!(roundtrip("SUM(C:A)"), "SUM(A:C)");
    assert_eq!(roundtrip("SUM(2:5)+1"), "SUM(2:5)+1");
    assert_eq!(roundtrip("Sheet2!AA:AB"), "Sheet2!AA:AB");
    assert_eq!(roundtrip("1:1*2"), "1:1*2");
}

#[test]
fn string_quotes_escaped() {
    assert_eq!(roundtrip(r#""a""b""#), r#""a""b""#);
}

#[test]
fn canonicalize_name_to_id() {
    let ast = parse_formula("Sheet2!A1+1").unwrap();
    let name_to_id = |n: &SheetName| {
        (n.as_str() == "Sheet2").then(|| Id::<Sheet>::from_text("s0_a1b2".to_owned()))
    };
    let canon = canonicalize(ast, &name_to_id);
    assert_eq!(render(&canon), "#s0_a1b2!A1+1");
}

#[test]
fn display_id_to_name() {
    let ast = parse_formula("#s0_a1b2!A1+1").unwrap();
    let id_to_name =
        |id: &Id<Sheet>| (id.as_str() == "s0_a1b2").then(|| SheetName::stored("Data".to_owned()));
    let disp = to_display_form(ast, &id_to_name);
    assert_eq!(render(&disp), "Data!A1+1");
}

#[test]
fn display_quotes_name_with_space() {
    let ast = parse_formula("#s0!A1").unwrap();
    let id_to_name =
        |id: &Id<Sheet>| (id.as_str() == "s0").then(|| SheetName::stored("My Sheet".to_owned()));
    let disp = to_display_form(ast, &id_to_name);
    assert_eq!(render(&disp), "'My Sheet'!A1");
}

/// An apostrophe inside a name doubles in the quoted form, and the parser
/// reads it back as one (`TRAME-236`).
#[test]
fn an_apostrophe_in_a_name_round_trips() {
    let ast = parse_formula("#s0!A1").unwrap();
    let id_to_name =
        |id: &Id<Sheet>| (id.as_str() == "s0").then(|| SheetName::stored("Bob's".to_owned()));
    let shown = render(&to_display_form(ast, &id_to_name));
    assert_eq!(shown, "'Bob''s'!A1");
    let back = parse_formula(&shown).unwrap();
    let name_to_id =
        |n: &SheetName| (n.as_str() == "Bob's").then(|| Id::<Sheet>::from_text("s0".to_owned()));
    assert_eq!(render(&canonicalize(back, &name_to_id)), "#s0!A1");
}

#[test]
fn unresolved_name_left_intact() {
    let ast = parse_formula("Ghost!A1").unwrap();
    let canon = canonicalize(ast, &|_| None);
    assert_eq!(render(&canon), "Ghost!A1");
}

#[test]
fn deleted_id_kept_in_hash_form() {
    let ast = parse_formula("#gone!A1").unwrap();
    let disp = to_display_form(ast, &|_| None);
    assert_eq!(render(&disp), "#gone!A1");
}
