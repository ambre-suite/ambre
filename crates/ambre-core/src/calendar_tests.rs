use super::{Month, Year};
use crate::Bounded;

#[test]
fn a_month_is_numbered_one_to_twelve_and_nothing_else_builds_one() {
    for refused in [i64::MIN, -1, 0, 13, 256 + 1, i64::MAX] {
        assert_eq!(Bounded::<Month>::numbered(refused), None, "{refused}");
    }
    assert_eq!(
        Bounded::<Month>::numbered(12).map(Bounded::<Month>::get),
        Some(12)
    );
    assert_eq!(
        Bounded::<Month>::numbered(1),
        Some(Bounded::<Month>::JANUARY)
    );
    assert_eq!(Bounded::<Month>::new(13), None);
}

#[test]
fn a_year_and_a_month_print_their_number() {
    assert_eq!(Year::new(-44).to_string(), "-44");
    assert_eq!(format!("{:02}", Bounded::<Month>::JANUARY), "01");
    assert_eq!(format!("{:?}", Bounded::<Month>::JANUARY), "Month(1)");
}
