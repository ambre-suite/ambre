use super::*;

#[test]
fn the_same_construct_twice_is_one_entry_with_its_count() {
    let mut report = WordReport::default();
    report.record(WordConstruct::Drawing, Outcome::Dropped);
    report.record(WordConstruct::Comment, Outcome::Carried);
    report.record(WordConstruct::Drawing, Outcome::Dropped);
    assert_eq!(report.entries().len(), 2);
    assert_eq!(
        report.count(WordConstruct::Drawing, Outcome::Dropped),
        Count::new(2)
    );
    assert!(!report.is_lossless());
}
