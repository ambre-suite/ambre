use super::{ContentHash, ContentHashError, FixedBytes, MediaAddress, Octets};
use crate::Count;
use crate::Validated;
use crate::index::Len;
use crate::span::StoredAsI64;
use crate::text_offset::Byte;

/// The hand-written `ByteSize` a `Count<Octets>` replaced: a transparent
/// `u64`, as it derived its serde.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
struct ByteSize(u64);

/// A size writes the bytes `ByteSize` wrote, in postcard and in JSON,
/// reads them back, and prints the old name.
#[test]
fn a_size_writes_the_bytes_of_the_type_it_replaced() {
    for n in [0, 7, 300, u64::from(u32::MAX) + 1, u64::MAX] {
        let size = Count::<Octets>::new(n);
        let old = ByteSize(n);
        let bytes = postcard::to_allocvec(&size).unwrap();
        assert_eq!(bytes, postcard::to_allocvec(&old).unwrap());
        assert_eq!(postcard::from_bytes::<Count<Octets>>(&bytes).unwrap(), size);
        let json = serde_json::to_string(&size).unwrap();
        assert_eq!(json, serde_json::to_string(&old).unwrap());
        assert_eq!(serde_json::from_str::<Count<Octets>>(&json).unwrap(), size);
    }
    assert_eq!(format!("{:?}", Count::<Octets>::new(4)), "ByteSize(4)");
    assert_eq!(Count::<Octets>::from_i64(-1), Count::<Octets>::ZERO);
    assert_eq!(Count::<Octets>::new(u64::MAX).to_i64_saturating(), i64::MAX);
}

/// A size reads as a length up to `u32::MAX`, and holds there past it:
/// it never truncates to the low 32 bits.
#[test]
fn a_size_past_an_index_length_saturates_at_its_top() {
    let len = |n: u64| Count::<Octets>::new(n).saturating_len();
    assert_eq!(len(7), Len::<Byte>::new(7));
    let top = u64::from(u32::MAX);
    assert_eq!(len(top), Len::<Byte>::new(u32::MAX));
    assert_eq!(len(top + 1), Len::<Byte>::new(u32::MAX));
    assert_eq!(len(top + 8), Len::<Byte>::new(u32::MAX));
    assert_eq!(len(u64::MAX), Len::<Byte>::new(u32::MAX));
}

#[test]
fn a_media_value_serializes_as_its_bare_inner_value() {
    let hex = "ab".repeat(32);
    let hash = Validated::<ContentHash>::parse(hex.clone()).unwrap();
    assert_eq!(format!("{hash:?}"), format!("ContentHash({hex:?})"));
    assert_eq!(hash.to_string(), hex);
    assert_eq!(
        serde_json::to_string(&hash).unwrap(),
        serde_json::to_string(&hex).unwrap()
    );
    assert_eq!(
        postcard::to_allocvec(&hash).unwrap(),
        postcard::to_allocvec(&hex).unwrap()
    );
}

#[test]
fn an_address_reads_back_from_its_hex_spelling() {
    let address = FixedBytes::<MediaAddress>::from_array([0xab; 32]);
    let hash = address.content_hash();
    assert_eq!(hash.as_str(), "ab".repeat(32));
    assert_eq!(FixedBytes::<MediaAddress>::of_hash(&hash), address);
}

/// The constructor and serde refuse an uppercase spelling and a wrong
/// length alike, so no reader takes a text that is no address.
#[test]
fn a_hash_takes_sixty_four_lowercase_hex_characters_alone() {
    let hex = "0a".repeat(32);
    assert_eq!(
        Validated::<ContentHash>::parse(hex.clone()).map(Validated::into_string),
        Ok(hex.clone())
    );
    let refused = [
        hex.to_uppercase(),
        hex[1..].to_owned(),
        format!("{hex}0"),
        "g".repeat(64),
        String::new(),
    ];
    for text in refused {
        assert_eq!(
            Validated::<ContentHash>::parse(text.clone()),
            Err(ContentHashError),
            "{text}"
        );
        let json = serde_json::to_string(&text).unwrap();
        assert!(
            serde_json::from_str::<Validated<ContentHash>>(&json).is_err(),
            "{text}"
        );
        let bytes = postcard::to_allocvec(&text).unwrap();
        assert!(
            postcard::from_bytes::<Validated<ContentHash>>(&bytes).is_err(),
            "{text}"
        );
    }
    let json = serde_json::to_string(&hex).unwrap();
    assert_eq!(
        serde_json::from_str::<Validated<ContentHash>>(&json)
            .unwrap()
            .as_str(),
        hex
    );
}
