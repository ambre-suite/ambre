use super::*;

#[test]
fn the_same_construct_twice_is_one_entry_with_its_count() {
    let mut report = Report::default();
    report.record(XlsxConstruct::Chart, Outcome::Dropped);
    report.record(XlsxConstruct::Merge, Outcome::Carried);
    report.record(XlsxConstruct::Chart, Outcome::Dropped);
    assert_eq!(report.entries().len(), 2);
    assert_eq!(
        report.count(XlsxConstruct::Chart, Outcome::Dropped),
        Count::new(2)
    );
    assert!(!report.is_lossless());
}
