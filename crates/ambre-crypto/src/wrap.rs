//! The version byte and the additional data of a wrapped document key.
//!
//! A wrap opens with the byte of its [`WrapVersion`]. Its additional data is
//! the wrap domain, that byte and the document it is for (audit `P59`). So a
//! genuine wrap of one document never opens as a wrap of another. A reader
//! refuses bytes no version it opens names before it derives anything.
//!
//! Version 2, the X-Wing wrap of `crate::kem_wrap`, is the only one written
//! and the only one opened (`SYNC-347`). Version 1, the static X25519 wrap,
//! keeps its byte so a reader names what it refuses.

use ambre_core::id::{Document, Id};

/// The domain the additional data of a wrap opens with. It is no other
/// seal's, so the bytes of a wrap never open as an update, a snapshot or a
/// sealed seed (audit `P59`).
const WRAP_AAD_DOMAIN: &[u8] = b"ambre-wrap";

/// The layout a wrap opens with, as its first byte (audit `P59`). A second
/// derivation or a second plaintext layout takes a second variant, and the
/// byte names it before any exchange runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrapVersion {
    /// The static X25519 wrap, which no reader opens any more (`SYNC-347`).
    V1,
    /// The X-Wing encapsulation of `crate::kem_wrap`, and the additional data
    /// of `wrap_aad`.
    V2,
}

impl WrapVersion {
    /// The byte the wrap spells the version with.
    #[must_use]
    pub const fn byte(self) -> u8 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
        }
    }

    /// The version `byte` spells, or `None` for a byte no wrap writes.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::V1),
            2 => Some(Self::V2),
            _ => None,
        }
    }
}

/// The additional data of a wrap of `version` for `document`: the wrap
/// domain, the version byte, then the 16 bytes of the document id.
pub(crate) fn wrap_aad(version: WrapVersion, document: Id<Document>) -> ambre_core::Aad {
    let mut aad = Vec::with_capacity(WRAP_AAD_DOMAIN.len() + 1 + 16);
    aad.extend_from_slice(WRAP_AAD_DOMAIN);
    aad.push(version.byte());
    aad.extend_from_slice(document.as_bytes());
    ambre_core::Aad::new(aad)
}
