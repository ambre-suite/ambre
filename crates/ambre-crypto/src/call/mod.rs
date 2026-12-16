//! The sender keys of a call and the seal of each chunk
//! (`ambre-spec-call-media.md section 3`, the chunk format).
//!
//! A chunk is one encoded picture or audio packet of a track. The transform seals it under the sender key
//! of its track, in the format the spec writes byte by byte:
//!
//! ```text
//! clear prefix | 0xFF | key identifier, 8 bytes | counter, 8 bytes | ciphertext | tag, 16 bytes
//! ```
//!
//! The header is the one of RFC 9605 with both lengths fixed at 8 bytes. So every chunk
//! carries a header of one size. The key schedule is the one of RFC 9605 over
//! HKDF-SHA256, for the private suite `0xF001`: ChaCha20-Poly1305 with a 16-byte tag. The
//! clear prefix and the header are the additional data.
//!
//! An audio chunk carries no prefix,
//! and its plaintext is padded to one size: a big-endian `u16` length, the clear chunk, then
//! zeros. A VP8 chunk keeps 10 bytes clear on a keyframe and 1 byte otherwise, as the
//! keyframe bit of its first byte names. Its plaintext is not padded (`ZK-028`).
//!
//! A sender key is drawn from the generator of the OS. A join moves it one generation up by
//! HKDF-SHA256. A wrap seals it to one recipient under the pair key of the two: one X-Wing
//! encapsulation each way between their signed joins, then HKDF-SHA256 (`CALL-169`). No door
//! builds one from a channel key or a document key (`CALL-002`).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use ambre_core::CHUNK_CONFIG_BYTE as CONFIG_BYTE;
use ambre_core::id::{Call, Channel, Id, User};
use ambre_core::{
    Authored, ChunkCounter, ClearChunk, Confidential, Count, ExchangePublicKey, FixedBytes,
    Instant, Issuer, KeyGeneration, KeyIdentifier, KeyIdentifierBytes, LogPlaces, MlDsaPublicKey,
    MlDsaSignature, Ms, Octets, PageLoad, Payload, PictureKind, Plaintext, PublicKey, SealedChunk,
    Secret, SenderIndex, SenderKeyWraps, Seq, Signature, SignedJoins, TimeSpan, Track, Transcript,
    XWingCiphertext, XWingPublicKey,
};
use chacha20poly1305::aead::AeadInPlace;
use chacha20poly1305::{ChaCha20Poly1305, KeyInit};
use ed25519_dalek::SigningKey;
use hkdf::Hkdf;
use sha2::Sha256;
use thiserror::Error;

use crate::error::CryptoError;
use crate::keys::DocumentKey;
use crate::random;

/// The size of every sealed audio chunk, in every call (`CALL-007`). `ambre-core` holds the
/// figure, and the format below must add up to it.
pub use ambre_core::AUDIO_CHUNK_SIZE;
pub use handoff::KeyHandoff;
pub use join::{AccountKeys, JoinClaim, SignedJoin};
pub use receive::ReceiveKeys;
#[cfg(test)]
use wrap::wrap_key;
pub use wrap::{
    CallKemKey, Departures, Encapsulation, OpenedWrap, PairHalf, PairKey, PairSide, WrapBinding,
    WrappedSenderKey, encapsulate, unwrap_sender_key, wrap_sender_key,
};

/// The sender key of a track and the seal of each chunk.
mod chunk;
#[cfg(test)]
use chunk::{AUDIO_CLEAR_CAP, HEADER_LEN, TAG_LEN};
use chunk::{
    CallFormat, ChunkKey, ChunkOpener, DEPARTURE_SLOTS, DEPARTURES_LEN, ENCAPSULATION_LEN,
    JOIN_DOMAIN, Layout, MAX_RATCHETS, OPENERS_PER_SENDER, Openers, PAIR_DOMAIN, ReplayWindow,
    SIGNED_JOIN_LEN, WRAP_DOMAIN, WRAP_LEN, WRAP_PLAIN_LEN, expand_32,
};
pub use chunk::{ChunkError, ChunkHeader, ChunkSealer, SWITCH_DELAY, SenderKey, VIDEO_OVERHEAD};
/// The handoff of a key between the Sync worker and the call worker.
mod handoff;
/// The signed join of a participant.
mod join;
/// The keys a receiver holds of each sender, and the chunks they open.
mod receive;
/// The unit tests of `chunk`.
#[cfg(test)]
#[path = "chunk_tests.rs"]
mod tests;
/// The X-Wing key of a call, the pair key and the wrap of a sender key.
mod wrap;
