use super::*;

fn forms(tag: &str) -> NumberForms {
    DocumentLocale::parse(tag).unwrap().forms()
}

/// `LOCALE-018`, `LOCALE-023`: a French reader reads and types a formula
/// with a decimal comma and semicolons, and the canonical text comes back.
#[test]
fn a_formula_takes_the_readers_separators_both_ways() {
    let fr = forms("fr");
    for (canonical, french) in [
        ("=SUM(1.5,2)", "=SUM(1,5;2)"),
        ("=IF(A1>0.25,\"a,b.c\",B2)", "=IF(A1>0,25;\"a,b.c\";B2)"),
        ("='My, sheet'!A1+1.5e3", "='My, sheet'!A1+1,5e3"),
        ("=ROUND(A1,2)", "=ROUND(A1;2)"),
        ("=SUM(A1:B2,C3)", "=SUM(A1:B2;C3)"),
        ("=1.5", "=1,5"),
    ] {
        assert_eq!(localized_formula(canonical, &fr), french, "{canonical}");
        assert_eq!(canonical_formula(french, &fr), canonical, "{french}");
    }
    // A canonical text a French reader types as it stands is kept.
    assert_eq!(canonical_formula("=SUM(1.5,2)", &fr), "=SUM(1.5,2)");
    // A locale with a decimal point keeps the canonical separators.
    assert_eq!(
        localized_formula("=SUM(1.5,2)", &forms("en")),
        "=SUM(1.5,2)"
    );
    assert_eq!(
        localized_formula("=SUM(1.5,2)", &forms("de-CH")),
        "=SUM(1.5,2)"
    );
}
