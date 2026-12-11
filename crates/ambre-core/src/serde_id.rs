//! Serde adapters for identifier serialization.
//!
//! By default, an identifier serializes as its bytes (transparent). The
//! [`text`] adapter writes an identifier as its hyphenated UUID string for a
//! JSON API, and a key identifier as its hex form.
//!
//! One generic adapter serves every identifier: the type of the field fixes
//! which one. Each field shape has its own module:
//!
//! | Field | Module |
//! | :--- | :--- |
//! | bare | `text` |
//! | `Option` | `text::option` |
//! | `Vec` | `text::vec` |
//! | `Option<Vec>` | `text::option_vec` |
//!
//! ```ignore
//! #[serde(with = "ambre_core::serde_id::text::option")]
//! user_id: Option<Id<User>>,
//! ```

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::FixedBytes;
use crate::id::{Entity, Id};
use crate::key_id::KeyId;
use crate::uuid::Uuid;

mod sealed {
    /// Closes [`super::TextId`]: the identifiers with a text form are listed in
    /// this module.
    pub trait Sealed {}
}

/// An identifier with a text form on the JSON wire. Sealed: a `Uuid`
/// identifier and a key identifier.
pub trait TextId: sealed::Sealed + Sized {
    /// The text form of the identifier.
    fn to_text(&self) -> String;

    /// Parses the identifier from its text form.
    ///
    /// # Errors
    ///
    /// The reason, when `text` is not the text form of an identifier.
    fn from_text(text: &str) -> Result<Self, String>;
}

impl<E: Entity<Repr = Uuid>> sealed::Sealed for Id<E> {}
impl<E: Entity<Repr = Uuid>> TextId for Id<E> {
    fn to_text(&self) -> String {
        self.to_string()
    }

    fn from_text(text: &str) -> Result<Self, String> {
        Self::parse_str(text).map_err(|error| error.to_string())
    }
}

impl sealed::Sealed for FixedBytes<KeyId> {}
impl TextId for FixedBytes<KeyId> {
    fn to_text(&self) -> String {
        self.to_hex()
    }

    fn from_text(text: &str) -> Result<Self, String> {
        Self::from_hex(text).map_err(|error| format!("not a key identifier: {error}"))
    }
}

fn texts_to_ids<I: TextId, E: serde::de::Error>(texts: Vec<String>) -> Result<Vec<I>, E> {
    texts
        .iter()
        .map(|text| I::from_text(text).map_err(E::custom))
        .collect()
}

/// The text adapter of an identifier.
pub mod text {
    use super::*;

    /// Writes the identifier as its text form.
    ///
    /// # Errors
    ///
    /// Whatever `serializer` refuses.
    pub fn serialize<I: TextId, S: Serializer>(id: &I, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&id.to_text())
    }

    /// Reads the identifier from its text form.
    ///
    /// # Errors
    ///
    /// A value that is not a string, or a string that is not the identifier.
    pub fn deserialize<'de, I: TextId, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<I, D::Error> {
        let text = String::deserialize(deserializer)?;
        I::from_text(&text).map_err(D::Error::custom)
    }

    /// The adapter of an optional identifier: `null` when absent.
    pub mod option {
        use super::super::*;

        /// Writes the identifier as its text form, or `null`.
        ///
        /// # Errors
        ///
        /// Whatever `serializer` refuses.
        pub fn serialize<I: TextId, S: Serializer>(
            id: &Option<I>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            id.as_ref().map(TextId::to_text).serialize(serializer)
        }

        /// Reads the identifier from its text form, or `null`.
        ///
        /// # Errors
        ///
        /// A value that is neither `null` nor the identifier's text.
        pub fn deserialize<'de, I: TextId, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<I>, D::Error> {
            Option::<String>::deserialize(deserializer)?
                .map(|text| I::from_text(&text).map_err(D::Error::custom))
                .transpose()
        }
    }

    /// The adapter of a list of identifiers.
    pub mod vec {
        use super::super::*;

        /// Writes each identifier as its text form.
        ///
        /// # Errors
        ///
        /// Whatever `serializer` refuses.
        pub fn serialize<I: TextId, S: Serializer>(
            ids: &[I],
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            serializer.collect_seq(ids.iter().map(TextId::to_text))
        }

        /// Reads each identifier from its text form.
        ///
        /// # Errors
        ///
        /// A value that is not a list, or an entry that is not the identifier.
        pub fn deserialize<'de, I: TextId, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Vec<I>, D::Error> {
            texts_to_ids(Vec::<String>::deserialize(deserializer)?)
        }
    }

    /// The adapter of an optional list of identifiers: `null` when absent.
    pub mod option_vec {
        use super::super::*;

        /// Writes each identifier as its text form, or `null`.
        ///
        /// # Errors
        ///
        /// Whatever `serializer` refuses.
        pub fn serialize<I: TextId, S: Serializer>(
            ids: &Option<Vec<I>>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            ids.as_ref()
                .map(|ids| ids.iter().map(TextId::to_text).collect::<Vec<_>>())
                .serialize(serializer)
        }

        /// Reads each identifier from its text form, or `null`.
        ///
        /// # Errors
        ///
        /// A value that is neither `null` nor a list of the identifier's text.
        pub fn deserialize<'de, I: TextId, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<Vec<I>>, D::Error> {
            Option::<Vec<String>>::deserialize(deserializer)?
                .map(texts_to_ids)
                .transpose()
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "serde_id_tests.rs"]
mod tests;
