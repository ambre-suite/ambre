use super::*;

/// An address is personal data: its `Debug` form prints its length alone.
#[test]
fn an_address_prints_its_length_and_none_of_its_text() {
    let printed = format!("{:?}", Email::from("ada@example.org"));
    assert_eq!(printed, "Email(15 chars)");
}
