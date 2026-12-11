use ambre_docx::model::WordDate;

use super::*;
use crate::read::values::{decode_name, odf_date};

#[test]
fn an_escaped_name_reads_as_its_characters() {
    assert_eq!(decode_name("Heading_20_1"), "Heading 1");
    assert_eq!(decode_name("a_b"), "a_b");
    assert_eq!(decode_name("x_zz_"), "x_zz_");
}

#[test]
fn a_length_reads_in_points_whatever_its_unit() {
    let close = |text: &str, pt: f32| {
        let got = points(text).expect("a length").get();
        assert!((got - pt).abs() < 0.01, "{text}: {got}");
    };
    close("1in", 72.0);
    close("2.54cm", 72.0);
    close("12pt", 12.0);
    assert!(points("12furlongs").is_none());
}

#[test]
fn a_date_with_no_zone_is_a_wall_time_and_a_zone_names_the_instant() {
    assert!(matches!(
        odf_date("2024-03-05T10:20:00"),
        Some(WordDate::Floating(_))
    ));
    let Some(WordDate::Zoned { utc, wall }) = odf_date("2024-03-05T10:20:00+01:00") else {
        panic!("a zoned date");
    };
    assert_eq!(wall.get() - utc.get(), 3_600_000);
}
