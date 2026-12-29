use ambre_core::FileRefusal;
use ambre_draw::Payload;

use super::*;
use crate::{
    Conversion, Converted, CsvCut, CsvDelimiter, CsvRecords, CsvRoom, FirstRecord, decode_answer,
    encode_request,
};

fn round_trip(conversion: &Conversion) -> Result<Converted, crate::ConvertError> {
    decode_answer(&run(&encode_request(conversion)?))
}

/// Room for every record and every field of a small file.
const ALL: CsvRoom = CsvRoom {
    first: FirstRecord::Kept,
    records: ambre_core::index::Len::new(100),
    fields: ambre_core::index::Len::new(100),
};

/// The fields of each record of `records`, owned.
fn owned(records: &CsvRecords) -> Vec<Vec<String>> {
    records
        .iter()
        .map(|record| record.fields().map(str::to_owned).collect())
        .collect()
}

/// The records a read of `data` answers, owned, its unreadable count and
/// its cut. `None` when the answer holds no records.
fn read(
    data: &[u8],
    delimiter: CsvDelimiter,
    room: CsvRoom,
) -> Option<(Vec<Vec<String>>, u32, CsvCut)> {
    let answer = round_trip(&Conversion::ReadCsv {
        data: Payload::new(data.to_vec()),
        delimiter,
        room,
    });
    let Ok(Converted::Records {
        records,
        unreadable,
        cut,
    }) = answer
    else {
        return None;
    };
    Some((owned(&records), unreadable.get(), cut))
}

#[test]
fn a_csv_file_reads_back_as_its_records() {
    let (records, unreadable, cut) =
        read(b"a;\"b;c\"\n1;2;3\n", CsvDelimiter::SEMICOLON, ALL).expect("a read answers records");
    assert_eq!(records, vec![vec!["a", "b;c"], vec!["1", "2", "3"]]);
    assert_eq!((unreadable, cut), (0, CsvCut::default()));
}

#[test]
fn written_records_read_back_unchanged() {
    let records = vec![
        vec!["x,y".to_owned(), "\"q\"".to_owned()],
        vec!["1".to_owned()],
    ];
    let Ok(Converted::File(bytes)) = round_trip(&Conversion::WriteCsv {
        records: records.clone(),
        delimiter: CsvDelimiter::COMMA,
    }) else {
        panic!("a write answers a file");
    };
    let (back, unreadable, _) =
        read(bytes.as_bytes(), CsvDelimiter::COMMA, ALL).expect("a read answers records");
    assert_eq!((back, unreadable), (records, 0));
}

#[test]
fn invalid_utf8_counts_as_unreadable() {
    let (records, unreadable, _) =
        read(b"ok\n\xff\xfe\nfine\n", CsvDelimiter::COMMA, ALL).expect("a read answers records");
    assert_eq!(unreadable, 1);
    assert_eq!(records.len(), 2);
}

/// The read drops the header and keeps its room. It
/// counts the readable records past the last row, and the fields of
/// kept records past the last column. A header's own fields count for
/// nothing.
#[test]
fn a_read_keeps_its_room_and_counts_what_it_cuts() {
    let room = CsvRoom {
        first: FirstRecord::Dropped,
        records: ambre_core::index::Len::new(2),
        fields: ambre_core::index::Len::new(2),
    };
    let (records, unreadable, cut) = read(
        b"h1,h2,h3,h4\na,b,c\nd\n\xff\ne,f,g\nh\n",
        CsvDelimiter::COMMA,
        room,
    )
    .expect("a read answers records");
    assert_eq!(records, vec![vec!["a", "b"], vec!["d"]]);
    assert_eq!(unreadable, 1);
    assert_eq!((cut.records.get(), cut.fields.get()), (2, 1));
}

#[test]
fn an_empty_document_is_refused_as_empty() {
    let answer = round_trip(&Conversion::WritePdf {
        document: Box::new(ambre_draw::list::PrintDocument::default()),
    });
    assert_eq!(
        answer,
        Err(crate::ConvertError::Refused(FileRefusal::Empty))
    );
}

#[test]
fn bytes_that_are_no_request_answer_a_refusal() {
    assert!(matches!(
        decode_answer(&run(&Payload::new(vec![0xff; 4]))),
        Err(crate::ConvertError::Refused(_))
    ));
}
