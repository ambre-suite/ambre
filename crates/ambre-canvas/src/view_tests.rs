use super::PointerButton;

/// The DOM numbers its buttons 0, 1 and 2; back, forward and the `-1`
/// of a move with no button read as another.
#[test]
fn the_dom_button_number_reads_as_its_button() {
    assert_eq!(PointerButton::from_dom(0), PointerButton::Primary);
    assert_eq!(PointerButton::from_dom(1), PointerButton::Auxiliary);
    assert_eq!(PointerButton::from_dom(2), PointerButton::Secondary);
    for other in [-1, 3, 4] {
        assert_eq!(PointerButton::from_dom(other), PointerButton::Other);
    }
}
