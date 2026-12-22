use super::*;

#[test]
fn the_letter_is_the_first_grapheme_cluster() {
    assert_eq!(letter("Once upon"), "O");
    assert_eq!(letter("e\u{301}t\u{e9}"), "e\u{301}");
}

#[test]
fn a_quotation_mark_before_the_letter_is_taken_along() {
    assert_eq!(letter("\u{201C}Hello\u{201D}"), "\u{201C}H");
    assert_eq!(letter("\"Hi"), "\"H");
    assert_eq!(letter("\u{ab} Bonjour"), "\u{ab}");
}

#[test]
fn a_text_that_opens_on_a_space_or_a_tab_draws_no_letter() {
    assert_eq!(letter(""), "");
    assert_eq!(letter(" Once"), "");
    assert_eq!(letter("\tOnce"), "");
}

#[test]
fn a_distance_out_of_range_is_held_to_it() {
    let pt = PrintLength::<Pt>::new;
    assert_eq!(held_distance(pt(6.0)), pt(6.0));
    assert_eq!(held_distance(pt(100.0)), MAX_DROP_CAP_DISTANCE);
    assert_eq!(held_distance(pt(-3.0)), PrintLength::ZERO);
    assert_eq!(held_distance(pt(f32::NAN)), PrintLength::ZERO);
}
