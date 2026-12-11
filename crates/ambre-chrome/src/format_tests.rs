use super::*;

/// A size names its points to one decimal, with no decimal when whole,
/// then the unit it is given (`CHROME-505`).
#[test]
fn a_size_names_its_points_then_its_unit() {
    let half = FontSize::new(14.5).expect("a size");
    assert_eq!(size_label(half, Some("pt")), "14.5 pt");
    assert_eq!(
        size_label(FontSize::from_whole_points(11), Some("pt")),
        "11 pt"
    );
    assert_eq!(size_label(FontSize::from_whole_points(11), None), "11");
}
