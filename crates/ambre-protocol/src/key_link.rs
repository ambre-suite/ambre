//! One link of a document's key chain (`ambre-spec-key-rotation.md`).
//!
//! A rotation leaves the previous key sealed under the new one and signed by
//! the rotator (`SYNC-116`). The relay stores the link and indexes it by the two
//! identifiers it names, and opens nothing: the sealed key is a client object.
//!
//! A link names the head of the membership log its rotator read, under the
//! signature of the seal. A client counts the link only when its signer held
//! a writing role at that head (`SYNC-204`).
//!
//! A link also commits to the digest of each wrap of the new key the rotation
//! posted, one per member (`SYNC-371`).

use ambre_core::id::{Document, Id, User};
use ambre_core::{Encoded, EncodedKeyLink, FixedBytes, KeyId, WrapDigest};
use serde::{Deserialize, Serialize};

use crate::error::{SerializationError, ValidationError};
use crate::membership::LogHead;

/// The most bytes a sealed previous key may take. One 32-byte key in the full
/// envelope fills about 220; the bound refuses a link padded to fill the
/// relay's table.
pub const MAX_SEALED_KEY_LEN: usize = 256;

/// One wrap of the new key a rotation posted, as its link commits to it
/// (`SYNC-371`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrapCommit {
    /// The member the wrap is for.
    pub member: Id<User>,
    /// The digest of the wrap (`ambre_crypto::kem_wrap::wrap_digest`).
    pub wrap: FixedBytes<WrapDigest>,
}

/// The previous key of `document_id`, sealed under the key `key` names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeyLink {
    /// The document whose keys the link chains.
    pub document_id: Id<Document>,
    /// The key the link starts from: the one installed by the rotation.
    pub key: FixedBytes<KeyId>,
    /// The key it seals: the one the rotation replaced.
    pub previous: FixedBytes<KeyId>,
    /// The head of the membership log the rotator read as it rotated. The
    /// additional data of the seal binds it, so the signature covers it and
    /// the relay cannot move it (`SYNC-204`).
    pub head: LogHead,
    /// The wraps of `key` the rotation posted, one per member in ascending
    /// order of member. The additional data of the seal binds them, so the
    /// rotator's signature commits to each (`SYNC-371`).
    pub wraps: Vec<WrapCommit>,
    /// `previous`, sealed under `key` and signed by the rotator. Its header
    /// names `key` and the rotator's signing key.
    pub sealed: ambre_core::Payload<ambre_core::SealedPreviousKey>,
}

impl KeyLink {
    /// Refuses a link the relay must not store.
    ///
    /// # Errors
    ///
    /// [`ValidationError::EmptyCiphertext`] for an empty seal,
    /// [`ValidationError::OversizedKeyLink`] past [`MAX_SEALED_KEY_LEN`], and
    /// [`ValidationError::SelfLink`] for a link that seals its own key.
    /// [`ValidationError::UnorderedWraps`] refuses wraps out of member order or
    /// two for one member.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.sealed.is_empty() {
            return Err(ValidationError::EmptyCiphertext);
        }
        if self.sealed.as_bytes().len() > MAX_SEALED_KEY_LEN {
            return Err(ValidationError::OversizedKeyLink);
        }
        if self.key == self.previous {
            return Err(ValidationError::SelfLink);
        }
        if !self
            .wraps
            .is_sorted_by(|a, b| a.member.as_bytes() < b.member.as_bytes())
        {
            return Err(ValidationError::UnorderedWraps);
        }
        Ok(())
    }

    /// The bytes a request carries.
    ///
    /// # Errors
    ///
    /// [`SerializationError::Postcard`] from the encoder.
    pub fn encode(&self) -> Result<Encoded<EncodedKeyLink>, SerializationError> {
        Ok(Encoded::new(postcard::to_allocvec(self)?))
    }

    /// Reads back what [`Self::encode`] wrote.
    ///
    /// # Errors
    ///
    /// [`SerializationError::Postcard`] for bytes that are not a link.
    pub fn decode(encoded: &Encoded<EncodedKeyLink>) -> Result<Self, SerializationError> {
        Ok(postcard::from_bytes(encoded.as_bytes())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(sealed: usize, previous: u8) -> KeyLink {
        KeyLink {
            document_id: Id::from_bytes([1; 16]),
            key: FixedBytes::from_array([2; 16]),
            previous: FixedBytes::from_array([previous; 16]),
            head: LogHead::EMPTY,
            wraps: Vec::new(),
            sealed: ambre_core::Payload::new(vec![7; sealed]),
        }
    }

    /// The relay stores a link of the size one key needs. It refuses an empty
    /// one, a padded one and one that seals its own key.
    #[test]
    fn a_link_the_relay_stores_seals_one_other_key() {
        assert_eq!(link(220, 3).validate(), Ok(()));
        assert_eq!(link(0, 3).validate(), Err(ValidationError::EmptyCiphertext));
        assert_eq!(
            link(MAX_SEALED_KEY_LEN + 1, 3).validate(),
            Err(ValidationError::OversizedKeyLink)
        );
        assert_eq!(link(220, 2).validate(), Err(ValidationError::SelfLink));
        let commit = |member: u8| WrapCommit {
            member: Id::from_bytes([member; 16]),
            wrap: FixedBytes::from_array([member; 32]),
        };
        let mut wraps = link(220, 3);
        wraps.wraps = vec![commit(1), commit(2)];
        assert_eq!(wraps.validate(), Ok(()));
        for unordered in [vec![commit(2), commit(1)], vec![commit(1), commit(1)]] {
            wraps.wraps = unordered;
            assert_eq!(wraps.validate(), Err(ValidationError::UnorderedWraps));
        }
        let sent = link(220, 3);
        assert_eq!(KeyLink::decode(&sent.encode().unwrap()).unwrap(), sent);
    }

    /// The seal travels as the byte string it always did, last in the link:
    /// its length as a varint, then the bytes.
    #[test]
    fn a_link_encodes_its_seal_as_a_plain_byte_string() {
        let link = link(220, 3).encode().unwrap();
        let encoded = link.as_bytes();
        let seal = [[0xdc, 0x01].as_slice(), &[7; 220]].concat();
        assert!(
            encoded.ends_with(&seal),
            "220 as a postcard varint, then the bytes"
        );
    }
}
