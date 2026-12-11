use super::*;

/// A value no encoder can write. Nothing the board sends serializes like
/// this; it exists so the failing arm of `sample_outcome` has an input.
struct Unwritable;

impl serde::Serialize for Unwritable {
    fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom(
            "this value refuses to be written",
        ))
    }
}

/// `TOILE-184`: a sample that does not encode is dropped. No frame
/// leaves, no error event reaches the user, and no delta is written. The
/// events the aging produced still go out.
#[test]
fn a_sample_that_will_not_encode_is_dropped_silently() {
    let aged = ToileEvent::PeerPresence(Vec::new());
    let out = sample_outcome(vec![aged], &Unwritable);
    assert!(out.ephemeral.is_none(), "no frame leaves");
    assert!(out.update.is_none(), "no delta is written");
    assert!(
        matches!(out.display.as_slice(), [ToileEvent::PeerPresence(_)]),
        "the aged set goes out, and no error does: {:?}",
        out.display
    );
}
