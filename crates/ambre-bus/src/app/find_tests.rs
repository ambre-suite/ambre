use super::{FindQuery, FindText, Match};
use ambre_core::StepDirection;
use ambre_core::index::{Delta, Len, Pos};

#[test]
fn an_empty_text_is_no_query() {
    assert_eq!(FindText::new(String::new()), None);
    let text = FindText::new("a".to_owned()).expect("a text");
    let query = FindQuery::new(text, ());
    assert_eq!(query.text.as_str(), "a");
}

/// A query's `Debug` form holds none of the typed text.
#[test]
fn a_query_prints_the_length_of_its_text_alone() {
    let text = FindText::new("secret plan".to_owned()).expect("a text");
    assert_eq!(format!("{text:?}"), "FindText(11 chars)");
    let query = format!("{:?}", FindQuery::new(text, ()));
    assert_eq!(query, "FindQuery { text: FindText(11 chars), options: () }");
}

#[test]
fn a_step_wraps_at_either_end_and_finds_nothing_in_an_empty_list() {
    let three = Len::<Match>::new(3);
    let (first, last) = (Pos::<Match>::ZERO, Pos::<Match>::new(2));
    let (forward, back) = (
        Delta::step(StepDirection::Forward),
        Delta::step(StepDirection::Backward),
    );
    assert_eq!(last.wrapped(forward, three), Some(first));
    assert_eq!(first.wrapped(back, three), Some(last));
    assert_eq!(first.wrapped(forward, three), Some(Pos::<Match>::new(1)));
    assert_eq!(first.wrapped(forward, Len::ZERO), None);
}
