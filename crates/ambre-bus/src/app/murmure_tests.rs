use super::{ChannelTopic, SealedChannelKey};
use ambre_core::Validated;
use ambre_core::{Ciphertext, FixedBytes, KeyId, Nonce, Payload};

/// A split gives back the parts a join wrote. Bytes too short to hold a
/// key id and a nonce give nothing.
#[test]
fn a_sealed_channel_key_splits_into_the_parts_it_joined() {
    let (key_id, nonce) = (
        FixedBytes::<KeyId>::from_array([3; 16]),
        FixedBytes::<Nonce>::from_array([7; 24]),
    );
    let ciphertext = Payload::<Ciphertext>::new(b"sealed".to_vec());
    let sealed = SealedChannelKey::from_parts(key_id, &nonce, &ciphertext);
    assert_eq!(sealed.key_id(), Some(key_id));
    assert_eq!(sealed.split(), Some((key_id, nonce, ciphertext)));
    let empty =
        SealedChannelKey::from_parts(key_id, &nonce, &Payload::<Ciphertext>::new(Vec::new()));
    assert_eq!(
        empty.split(),
        Some((key_id, nonce, Payload::<Ciphertext>::new(Vec::new())))
    );
    let short = SealedChannelKey::from_bytes(vec![3; 39]);
    assert_eq!(short.key_id(), Some(key_id));
    assert_eq!(short.split(), None);
    assert_eq!(SealedChannelKey::from_bytes(vec![3; 15]).key_id(), None);
}

/// An empty topic is no topic: it cannot be built, nor decoded from the
/// wire, so the catalogue never stores an empty string.
#[test]
fn a_topic_is_never_empty() {
    assert_eq!(
        Validated::<ChannelTopic>::parse(""),
        Err("a topic is never empty")
    );
    let figures = Validated::<ChannelTopic>::parse("the weekly figures").expect("a topic");
    assert_eq!(figures.as_str(), "the weekly figures");

    let bytes = postcard::to_allocvec(&figures).expect("encode");
    assert_eq!(
        bytes,
        postcard::to_allocvec("the weekly figures").expect("encode")
    );
    assert_eq!(
        serde_json::to_string(&figures).expect("encode"),
        "\"the weekly figures\""
    );
    assert_eq!(
        postcard::from_bytes::<Validated<ChannelTopic>>(&bytes),
        Ok(figures)
    );
    let empty = postcard::to_allocvec("").expect("encode");
    assert!(postcard::from_bytes::<Validated<ChannelTopic>>(&empty).is_err());
}
