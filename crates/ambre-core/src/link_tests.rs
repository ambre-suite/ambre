use super::*;

/// A target's `Debug` form holds none of its text, so a log carries none.
#[test]
fn a_target_prints_its_length_and_none_of_its_text() {
    let url = LinkUrl::from("https://a.example");
    assert_eq!(format!("{url:?}"), "LinkUrl(17 chars)");
}
