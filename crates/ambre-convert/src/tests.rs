use ambre_draw::Payload;

use super::*;

#[test]
fn a_refused_separator_does_not_decode() {
    let bytes = postcard::to_allocvec(&b'"').expect("a byte encodes");
    assert!(postcard::from_bytes::<CsvDelimiter>(&bytes).is_err());
    let bytes = postcard::to_allocvec(&b';').expect("a byte encodes");
    assert_eq!(
        postcard::from_bytes::<CsvDelimiter>(&bytes).ok(),
        Some(CsvDelimiter::SEMICOLON)
    );
}

#[test]
fn bytes_that_are_no_answer_are_malformed() {
    assert_eq!(
        decode_answer(&Payload::new(vec![0xff, 0xff])),
        Err(ConvertError::Malformed)
    );
}
