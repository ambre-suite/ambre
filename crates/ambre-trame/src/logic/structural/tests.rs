use super::may_qualify;

/// A derived reference carries `#`, and a qualifier `!`: only the second
/// sends a formula of another sheet through the walk.
#[test]
fn only_a_qualifier_sends_another_sheets_formula_through_the_walk() {
    assert!(
        !may_qualify("{a1_2#b3_4|c5_6#d7_8}*2"),
        "an element separator"
    );
    assert!(!may_qualify("SUM({a1_2|c5_6}:{a1_3|c5_6})"));
    assert!(may_qualify("#s1_2!{a1_2#b3_4|c5_6}+1"), "an id qualifier");
    assert!(may_qualify("'My Sheet'!A1"), "a name qualifier");
}
