//! The form crosses the module boundary as postcard bytes ([`FormBytes`]).
//! It nests a list item and a table cell, and each reader caps the nesting,
//! so postcard recurses a bounded depth.

use ambre_core::{Payload, PayloadKind};
use serde::{Deserialize, Serialize};

/// The role of the form, or of a report of the mapping, as it crosses the
/// module boundary: postcard bytes. `Payload<FormBytes>`.
pub enum FormBytes {}

impl PayloadKind for FormBytes {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("FormBytes");
}

/// Why bytes that crossed the module boundary hold no form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the converter answered bytes that hold no form")]
pub struct FormDecodeError;

/// The postcard bytes of `value`, one of the shapes that cross.
///
/// # Errors
///
/// [`FormDecodeError`] when postcard cannot write the value, which a value
/// built from these types never triggers.
pub fn encode<T: Serialize>(value: &T) -> Result<Payload<FormBytes>, FormDecodeError> {
    postcard::to_allocvec(value)
        .map(Payload::new)
        .map_err(|_| FormDecodeError)
}

/// The value `bytes` hold.
///
/// # Errors
///
/// [`FormDecodeError`] for bytes that decode to no value of `T`.
pub fn decode<T: for<'de> Deserialize<'de>>(
    bytes: &Payload<FormBytes>,
) -> Result<T, FormDecodeError> {
    postcard::from_bytes(bytes.as_bytes()).map_err(|_| FormDecodeError)
}
