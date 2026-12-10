//! The postcard bytes a request and its answer cross as.

use ambre_core::{Payload, PayloadKind};

use crate::{Answer, Conversion, ConvertError, Converted};

/// The role of a request as it crosses into the module: the postcard bytes of
/// a [`Conversion`]. `Payload<EncodedRequest>`.
pub enum EncodedRequest {}

impl PayloadKind for EncodedRequest {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EncodedRequest");
}

/// The role of an answer as it crosses back: the postcard bytes of an
/// [`Answer`]. `Payload<EncodedAnswer>`.
pub enum EncodedAnswer {}

impl PayloadKind for EncodedAnswer {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EncodedAnswer");
}

/// The request as the module reads it.
///
/// # Errors
///
/// [`ConvertError::Refused`] when postcard cannot write the request, which a
/// request built from these types never triggers.
pub fn encode_request(conversion: &Conversion) -> Result<Payload<EncodedRequest>, ConvertError> {
    postcard::to_allocvec(conversion)
        .map(Payload::new)
        .map_err(|_| ConvertError::Refused(ambre_core::FileRefusal::Request))
}

/// The answer the module wrote, read back.
///
/// # Errors
///
/// [`ConvertError::Malformed`] for bytes that decode to no answer, and
/// [`ConvertError::Refused`] for the converter's own refusal.
pub fn decode_answer(bytes: &Payload<EncodedAnswer>) -> Result<Converted, ConvertError> {
    let answer: Answer =
        postcard::from_bytes(bytes.as_bytes()).map_err(|_| ConvertError::Malformed)?;
    answer.map_err(ConvertError::Refused)
}
