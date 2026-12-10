use super::{Refused, Refuses};
use std::fmt;

/// A test refusal of a byte, printed in hex.
enum Separator {}
impl Refuses for Separator {
    type Raw = u8;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("InvalidSeparator");
    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "byte {raw:#04x} separates nothing")
    }
}

/// A test refusal of a word.
enum Word {}
impl Refuses for Word {
    type Raw = String;
    const NAME: crate::StaticKey<crate::DebugNames> = crate::StaticKey::new("UnknownWord");
    fn message(raw: &Self::Raw, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown word: {raw}")
    }
}

#[test]
fn a_refusal_echoes_its_value_in_its_message_and_its_debug_name() {
    let byte = Refused::<Separator>::new(b'"');
    assert_eq!(byte.get(), b'"');
    assert_eq!(byte.to_string(), "byte 0x22 separates nothing");
    assert_eq!(format!("{byte:?}"), "InvalidSeparator(34)");
    assert_eq!(byte, Refused::new(b'"'));
    let word = Refused::<Word>::new("maybe".to_owned());
    assert_eq!(word.as_str(), "maybe");
    assert_eq!(word.to_string(), "unknown word: maybe");
    assert_eq!(format!("{word:?}"), "UnknownWord(\"maybe\")");
    assert_eq!(word.clone(), word);
    let boxed: Box<dyn std::error::Error> = Box::new(word);
    assert_eq!(boxed.to_string(), "unknown word: maybe");
}
