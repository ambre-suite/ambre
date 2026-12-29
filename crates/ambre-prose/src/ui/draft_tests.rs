#[test]
fn a_draft_insertion_prints_its_text_by_length_alone() {
    let change = super::Change::Insert("typed".into(), crate::message::HeldMarks::default());
    assert!(crate::logic::redact::tests::hides(&change, "typed"));
}
