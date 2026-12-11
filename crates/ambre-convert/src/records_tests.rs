use super::*;

fn flat(text: &str, fields: &[u32], records: &[u32]) -> FlatRecords {
    FlatRecords {
        text: text.to_owned(),
        field_ends: fields.iter().map(|&end| Pos::new(end)).collect(),
        record_ends: records.iter().map(|&end| Pos::new(end)).collect(),
    }
}

fn read_back(records: &CsvRecords) -> Vec<Vec<&str>> {
    records.iter().map(|r| r.fields().collect()).collect()
}

#[test]
fn pushed_records_read_back_in_order() {
    let mut records = CsvRecords::default();
    assert_eq!(records.push(["a", "", "bc"]), Ok(()));
    assert_eq!(records.push([]), Ok(()));
    assert_eq!(records.push(["\u{e9}t\u{e9}"]), Ok(()));
    assert_eq!(
        read_back(&records),
        vec![vec!["a", "", "bc"], vec![], vec!["\u{e9}t\u{e9}"]]
    );
    assert_eq!(records.len(), Len::new(3));
    let lens: Vec<_> = records.iter().map(|r| r.len().get()).collect();
    assert_eq!(lens, [3, 0, 1]);
}

#[test]
fn records_survive_postcard() {
    let mut records = CsvRecords::default();
    assert_eq!(records.push(["x", "y"]), Ok(()));
    assert_eq!(records.push(["z"]), Ok(()));
    let bytes = postcard::to_allocvec(&records).expect("records encode");
    let back: CsvRecords = postcard::from_bytes(&bytes).expect("records decode");
    assert_eq!(back, records);
}

#[test]
fn an_offset_outside_the_text_is_refused() {
    let cases = [
        (flat("ab", &[3], &[1]), RecordsRefusal::FieldEnd),
        (flat("ab", &[2, 1], &[2]), RecordsRefusal::FieldEnd),
        (flat("\u{e9}", &[1], &[1]), RecordsRefusal::FieldEnd),
        (flat("ab", &[1, 2], &[3]), RecordsRefusal::RecordEnd),
        (flat("ab", &[1, 2], &[2, 1]), RecordsRefusal::RecordEnd),
    ];
    for (flat, refusal) in cases {
        assert_eq!(CsvRecords::try_from(flat), Err(refusal));
    }
}
