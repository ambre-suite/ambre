//! UUID v7 wrapper (`[u8; 16]`).
//!
//! Provides a type-safe wrapper around a 128-bit UUID v7 with serde support,
//! generation, and conversion to/from string.

use serde::de::{Deserializer, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid as ExternalUuid;

use crate::error::UuidError;

/// A 128-bit UUID v7.
///
/// Stored as a `[u8; 16]` in big-endian order (as per RFC 4122).
/// The internal representation is opaque; use `as_bytes()` or `to_string()` for exposure.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub struct Uuid([u8; 16]);

impl Uuid {
    /// Creates a new UUID v7 using the current timestamp and random bytes.
    ///
    /// This uses the `uuid` crate's `Uuid::now_v7()` which guarantees monotonicity
    /// within the same millisecond.
    pub fn new() -> Self {
        let uuid = ExternalUuid::now_v7();
        Self(*uuid.as_bytes())
    }

    /// Creates a UUID from a 16-byte array.
    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }

    /// Returns the underlying 16-byte array.
    pub const fn as_bytes(&self) -> &[u8; 16] {
        &self.0
    }

    /// Converts the UUID to a standard hexadecimal string with hyphens.
    pub fn to_hyphenated(&self) -> String {
        ExternalUuid::from_bytes(self.0).to_string()
    }

    /// Converts the UUID to its 32 lowercase hexadecimal digits, without
    /// hyphens.
    pub fn to_simple(&self) -> String {
        ExternalUuid::from_bytes(self.0).simple().to_string()
    }

    /// Creates a UUID from a slice of bytes.
    ///
    /// Returns an error if the slice length is not 16.
    ///
    /// # Errors
    ///
    /// [`UuidError::InvalidLength`], carrying the length it received.
    pub fn from_slice(slice: &[u8]) -> Result<Self, UuidError> {
        slice
            .try_into()
            .map(Self)
            .map_err(|_| UuidError::InvalidLength(slice.len()))
    }

    /// Parses a UUID from a string representation.
    ///
    /// Accepts both hyphenated and non-hyphenated forms.
    ///
    /// # Errors
    ///
    /// [`UuidError::InvalidString`] when `s` is not a UUID in either form.
    pub fn parse_str(s: &str) -> Result<Self, UuidError> {
        Ok(Self(*ExternalUuid::parse_str(s)?.as_bytes()))
    }
}

/// Reads the 16 bytes as the derive of `[u8; 16]` reads them: a tuple of
/// 16 elements, in any format. serde unrolls that read into 16 calls, about
/// 1 KB of the Sync worker. A loop over the elements reads the same bytes
/// (`ambre-spec-budgets.md` section 5).
impl<'de> Deserialize<'de> for Uuid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_tuple(16, UuidVisitor)
    }
}

/// The visitor of [`Uuid`]'s tuple of bytes.
struct UuidVisitor;

impl<'de> Visitor<'de> for UuidVisitor {
    type Value = Uuid;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an array of length 16")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Uuid, A::Error> {
        let mut bytes = [0; 16];
        crate::fixed_bytes::read_tuple(&mut seq, &mut bytes, &self)?;
        Ok(Uuid(bytes))
    }
}

impl Default for Uuid {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Uuid({})", self.to_hyphenated())
    }
}

impl fmt::Display for Uuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hyphenated())
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "uuid_tests.rs"]
mod tests;
