use super::*;
use crate::logic::test_support::rect;

/// `TRAME-FEAT-048`, `TRAME-FEAT-102`: the refusal names the range and the
/// reason, and counts the cells a batch left.
#[test]
fn a_refusal_names_the_range_the_reason_and_the_cells_left() {
    let range = rect(1, 2, 7, 2);
    assert_eq!(
        refusal(range, Count::ZERO, None, "Agreed with the bank."),
        "C2:C8 is protected: Agreed with the bank. Ask the owner to let you write here."
    );
    assert_eq!(
        refusal(range, Count::ZERO, None, ""),
        "C2:C8 is protected. Ask the owner to let you write here."
    );
    assert_eq!(
        refusal(range, Count::new(1), None, ""),
        "1 protected cell kept its value. C2:C8 is protected. Ask the owner to let you write here."
    );
    assert!(
        refusal(range, Count::new(3), None, "").starts_with("3 protected cells kept their value.")
    );
}

/// `TRAME-FEAT-048`: the refusal names whom to ask.
#[test]
fn a_refusal_names_who_protected_the_range() {
    let lea = Validated::<DisplayName>::parse("Léa").expect("a name");
    assert_eq!(
        refusal(rect(1, 2, 7, 2), Count::ZERO, Some(&lea), "Agreed"),
        "C2:C8 is protected: Agreed. Ask Léa to let you write here."
    );
}

/// `TRAME-FEAT-050`: the word on a breach names the range and the reason.
#[test]
fn a_breach_names_the_range_and_the_reason() {
    let cell = rect(0, 0, 0, 0);
    assert_eq!(
        breach(cell, "Agreed"),
        "A collaborator wrote in A1, which is protected: Agreed."
    );
    assert_eq!(
        breach(cell, " "),
        "A collaborator wrote in A1, which is protected."
    );
}
