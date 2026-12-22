//! Compression + cryptographic envelope for the three wire messages.
//!
//! Pure functions (no `SyncState`), host-testable without network or WASM. Each
//! outbound CRDT payload is compressed (a one-byte version prefix records how),
//! and the version+body plaintext is sealed with `ambre-crypto`. The parts are
//! then assembled into an `ambre_protocol::{Update,Snapshot,Ephemeral}`. The
//! inbound path is the exact inverse. The version byte lives **inside** the
//! ciphertext, so it stays opaque to the Blind Relay.
//!
//! Pipeline reference: `ambre-spec-sealed-envelope.md`.

use ambre_core::activity::{ActivitySummary, SummaryError};
use ambre_core::authorship::SessionNonce;
use ambre_core::id::{Document, Id};
use ambre_core::{
    Aad, Confidential, Count, EphemeralBytes, FixedBytes, KeyId, MediaBytes, Octets, Payload,
    Plaintext, PublicKey, Relay, Seq, SnapshotBytes,
};
use ambre_core::{ChannelMention, PushRoute};
use ambre_crypto::{CryptoError, DocumentKey, Sealed, envelope};
use ambre_protocol::messages::{Ciphertext, CommitmentTag, Nonce, Signature};
use ambre_protocol::public_data::{EphemeralPublicData, SnapshotPublicData, UpdatePublicData};
use ambre_protocol::ws::WsClientMsg;
use ambre_protocol::{Ephemeral, Snapshot, Update};
use ed25519_dalek::SigningKey;
use ruzstd::encoding::{CompressionLevel, compress_to_vec};
use thiserror::Error;

use frame::object_bytes;
#[cfg(test)]
pub use frame::snapshot_blob;
pub use frame::{
    BlobConfirmation, FetchedBlob, SealedBlob, SealedFrame, SnapshotDraft, StoredObject,
    blob_digest, ephemeral_frame, object_blob, sign_confirmation, update_frame,
};
#[cfg(test)]
use object::OBJECT_HEADER;
use object::object_aad;
#[cfg(test)]
pub use object::seal_link;
pub use object::{
    media_aad, name_aad, object_author, object_key, open_link, open_object, seal_link_committing,
    seal_object,
};

/// What leaves the worker: the wire frames, the stored blobs and the snapshot drafts.
mod frame;
/// The standalone objects, a document name or a media blob, and the key links of a rotation.
mod object;
/// The size buckets a sealed Murmure update takes.
mod pad;
/// The compression, the three seals and the three opens of a frame.
mod seal;
pub use pad::Padding;
#[cfg(test)]
pub use seal::UpdateBody;
#[cfg(test)]
pub use seal::seal_update;
#[cfg(test)]
use seal::{
    COMPRESS_THRESHOLD, CompressionVersion, MAX_DECOMPRESS_RATIO, MIN_DECOMPRESS_CEILING,
    SummaryMarker, aad_of, compress, decompress, sealed_from,
};
use seal::{ObjectLayout, check_key};
pub use seal::{
    PipelineError, Posting, ServedSnapshot, UpdateFrame, decode_snapshot_blob, ephemeral_signed,
    open_ephemeral, open_snapshot, open_update, presence_body, seal_ephemeral, seal_snapshot,
    seal_update_as, split_presence_body, split_update_body, update_body, update_signed,
};
/// The unit tests of the compression, the seals and the opens.
#[cfg(test)]
#[path = "seal_tests.rs"]
mod tests;
