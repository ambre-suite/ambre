use super::*;
use ambre_bus::{Authored, Instant};

/// A value no encoder can write. Nothing the board holds serializes like
/// this; it exists so the failing arm of `encode` has an input.
struct Unwritable;

impl serde::Serialize for Unwritable {
    fn serialize<S: serde::Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(serde::ser::Error::custom(
            "this value refuses to be written",
        ))
    }
}

/// An encode that fails answers a typed error, not an empty outcome
/// (`TOILE-FEAT-064`). The caller can tell it from a reaction that landed.
#[test]
fn a_reaction_that_will_not_encode_answers_a_write_failure() {
    let answer = encode(&Unwritable);
    assert!(matches!(answer, Err(ToileError::WriteFailed)));
}

/// `TOILE-FEAT-064`: the reaction the board actually stores encodes, so the
/// failing arm is the only one that carries an error.
#[test]
fn a_reaction_encodes() {
    let reaction = Reaction {
        kind: ReactionKind::Emoji(ambre_bus::Emoji::from("+1")),
        ts: Instant::<Authored>::new(0),
    };
    assert!(encode(&reaction).is_ok());
}
