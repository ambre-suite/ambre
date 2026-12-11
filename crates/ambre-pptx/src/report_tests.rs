use super::*;

#[test]
fn the_same_construct_twice_is_one_entry_with_its_count() {
    let mut report = DeckReport::default();
    report.record(DeckConstruct::Chart, DeckOutcome::Dropped);
    report.record(DeckConstruct::Group, DeckOutcome::Approximated);
    report.record(DeckConstruct::Chart, DeckOutcome::Dropped);
    assert_eq!(report.entries().len(), 2);
    assert_eq!(
        report.count(DeckConstruct::Chart, DeckOutcome::Dropped),
        Count::new(2)
    );
}
