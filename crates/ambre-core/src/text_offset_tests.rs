use super::*;

/// One code point of each UTF-8 width: 1, 2, 3 and 4 bytes.
const MIXED: &str = "a\u{e9}\u{20ac}\u{1f600}b";

fn chars(at: u32) -> Pos<Char> {
    Pos::<Char>::new(at)
}

fn bytes(at: usize) -> Pos<Byte> {
    Pos::<Byte>::from_usize(at)
}

/// A redacted text prints its code-point count, spelled `N chars`.
#[test]
fn a_redacted_text_prints_its_length_in_chars() {
    assert_eq!(format!("{:?}", RedactedChars::of(MIXED)), "5 chars");
}

#[test]
fn a_text_counts_its_code_points_not_its_bytes() {
    assert_eq!(char_len(""), Len::<Char>::ZERO);
    assert_eq!(char_len("abc"), Len::<Char>::new(3));
    assert_eq!(char_len(MIXED), Len::<Char>::new(5));
}

#[test]
fn a_code_point_maps_to_the_byte_it_starts_at() {
    assert_eq!(char_to_byte("abc", chars(2)), bytes(2));
    let starts: Vec<usize> = (0..=5)
        .map(|at| char_to_byte(MIXED, chars(at)).to_usize())
        .collect();
    assert_eq!(starts, vec![0, 1, 3, 6, 10, 11]);
    assert_eq!(char_to_byte(MIXED, chars(9)), bytes(MIXED.len()));
}

#[test]
fn a_byte_maps_back_to_its_code_point() {
    for (at, byte) in [0, 1, 3, 6, 10, 11].into_iter().enumerate() {
        assert_eq!(byte_to_char(MIXED, bytes(byte)), chars(at as u32));
    }
    // A byte inside the 3-byte euro sign counts that code point.
    assert_eq!(byte_to_char(MIXED, bytes(4)), chars(3));
    assert_eq!(byte_to_char(MIXED, bytes(99)), chars(5));
}

#[test]
fn a_span_maps_its_two_ends() {
    let span = Span::<Char>::new(chars(1), chars(4));
    let mapped = char_span_to_bytes(MIXED, span);
    assert_eq!(mapped, Span::<Byte>::new(bytes(1), bytes(10)));
    assert_eq!(byte_span_to_chars(MIXED, mapped), span);
}

#[test]
fn a_surrogate_pair_is_two_utf16_units_and_one_code_point() {
    let text = "\u{1f600}ab";
    assert_eq!(char_to_utf16(text, chars(1)), Pos::<Utf16>::new(2));
    assert_eq!(char_to_utf16(text, chars(3)), Pos::<Utf16>::new(4));
    assert_eq!(char_to_utf16(text, chars(7)), Pos::<Utf16>::new(4));
    assert_eq!(utf16_to_char(text, Pos::<Utf16>::new(2)), chars(1));
    // Between the two halves of the pair, the offset stays before it.
    assert_eq!(utf16_to_char(text, Pos::<Utf16>::new(1)), chars(0));
    assert_eq!(utf16_to_char(text, Pos::<Utf16>::new(9)), chars(3));
    assert_eq!(
        utf16_to_char(MIXED, char_to_utf16(MIXED, chars(4))),
        chars(4)
    );
}
