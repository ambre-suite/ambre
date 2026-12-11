use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use proptest::prelude::*;

use super::{Alphabet, decode, encode};

/// The crate engine this codec replaces, for each alphabet.
fn engine(alphabet: Alphabet) -> base64::engine::GeneralPurpose {
    match alphabet {
        Alphabet::Standard => STANDARD,
        Alphabet::UrlSafe => URL_SAFE,
    }
}

fn alphabet() -> impl Strategy<Value = Alphabet> {
    prop_oneof![Just(Alphabet::Standard), Just(Alphabet::UrlSafe)]
}

/// A text near base64: symbols of both alphabets, the pad, and bytes
/// outside every alphabet, so each refusal of the crate is drawn.
fn near_text() -> impl Strategy<Value = String> {
    proptest::collection::vec(
        prop_oneof![
            8 => proptest::sample::select(
                b"AQgw/+_-=".iter().map(|&b| char::from(b)).collect::<Vec<_>>()
            ),
            4 => proptest::char::range('A', 'z'),
            1 => Just('\n'),
            1 => Just('\u{e9}'),
        ],
        0..24,
    )
    .prop_map(|chars| chars.into_iter().collect())
}

/// The text of some bytes with one symbol overwritten, so a pad, a
/// trailing bit or a foreign symbol lands inside an otherwise valid text.
fn mutated_text() -> impl Strategy<Value = String> {
    (
        alphabet(),
        proptest::collection::vec(any::<u8>(), 1..20),
        any::<prop::sample::Index>(),
        proptest::sample::select(b"AB/+-_=*".to_vec()),
    )
        .prop_map(|(alphabet, bytes, at, symbol)| {
            let mut text = encode(alphabet, &bytes).into_bytes();
            let at = at.index(text.len());
            if let Some(slot) = text.get_mut(at) {
                *slot = symbol;
            }
            String::from_utf8(text).unwrap_or_default()
        })
}

proptest! {
    /// The codec writes, byte for byte, the text the crate writes.
    #[test]
    fn the_codec_writes_the_text_of_the_crate(
        alphabet in alphabet(),
        bytes in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        prop_assert_eq!(encode(alphabet, &bytes), engine(alphabet).encode(&bytes));
    }

    /// The codec reads back what it writes.
    #[test]
    fn the_codec_reads_what_it_writes(
        alphabet in alphabet(),
        bytes in proptest::collection::vec(any::<u8>(), 0..200),
    ) {
        prop_assert_eq!(decode(alphabet, &encode(alphabet, &bytes)), Ok(bytes));
    }

    /// The codec refuses each text the crate refuses, and reads the
    /// bytes the crate reads from every other.
    #[test]
    fn the_codec_reads_and_refuses_as_the_crate(
        alphabet in alphabet(),
        text in prop_oneof![near_text(), mutated_text()],
    ) {
        prop_assert_eq!(
            decode(alphabet, &text).ok(),
            engine(alphabet).decode(text.as_bytes()).ok()
        );
    }
}

/// The edges a random draw reaches seldom, each against the crate.
#[test]
fn the_codec_meets_the_crate_on_each_edge() {
    let edges = [
        "", "=", "==", "====", "A===", "AA==", "AB==", "AAA=", "AAB=", "AAAA", "AA=A", "A=AA",
        "AA==AAAA", "AAA=AAAA", "AAAAAA", "AA", "AAA", "AA===", "Zg==", "Zm8=", "Zm9v",
    ];
    for alphabet in [Alphabet::Standard, Alphabet::UrlSafe] {
        for text in edges {
            assert_eq!(
                decode(alphabet, text).ok(),
                engine(alphabet).decode(text).ok(),
                "{alphabet:?} on {text:?}"
            );
        }
    }
}
