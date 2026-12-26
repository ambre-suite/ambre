//! Wire protocol types for Ambre client-server communication.
//!
//! Defines all network messages: updates, snapshots, ephemerals, WebSocket frames,
//! and the signalling of a call.
//!
//! This crate is the single source of truth for wire types; neither `ambre-sync`
//! nor `ambre-server` redefine these structures.

// No hand-written `unsafe` in this crate (constitution pillar): any future
// `unsafe` block breaks the build.
#![forbid(unsafe_code)]
// A length, count, position or version here comes from the wire or a peer, so
// an overflow, a wrap or an arithmetic panic is refused. A test asserts by
// panicking, so the lint stops at its boundary, as the panic lints of
// `clippy.toml` do (`ARCH-028`).
#![cfg_attr(not(test), deny(clippy::arithmetic_side_effects))]

/// The deletion of an account and its proof.
pub mod account_deletion;
/// The bounds of an avatar picture.
pub mod avatar;
/// The payload a removal of a catalogue entry signs.
pub mod catalogue_removal;
/// The errors a decode or a version check returns.
pub mod error;
/// The wire form of one link of a key chain.
pub mod key_link;
/// The payload a first key store signs.
pub mod key_registration;
/// The re-seal of the Master Seed and its proof.
pub mod master_rotation;
/// The entries of the signed membership log.
pub mod membership;
/// The update, the snapshot and the ephemeral as the wire carries them.
pub mod messages;
/// The cleartext metadata the relay reads.
pub mod public_data;
/// The open sessions of an account.
pub mod sessions;
/// The messages that set up a call.
pub mod signaling;
/// The payload a snapshot confirmation signs.
pub mod snapshot_confirm;
/// The payload a snapshot mismatch report signs.
pub mod snapshot_report;
/// The payload an erasure of a thread name signs.
pub mod thread_erasure;
/// The canonical bytes under a signature.
pub mod transcript;
/// The version byte and its check.
pub mod version;
/// The frames of the multiplexed WebSocket.
pub mod ws;

// Re-exports for convenient consumption.
pub use avatar::{AVATAR_CAP, AVATAR_EDGE, AvatarSizeRefused, check_avatar_size};
pub use error::Error;
pub use key_link::{KeyLink, WrapCommit};
pub use membership::{
    DOCUMENT_CAPS_MAX, DocumentCap, DocumentCaps, Elsewhere, EntryDigest, LogHead, LogPlaces,
    MEMBER_KEYS_DOMAIN, MembershipAct, MembershipEntry, REQUEST_BODY_MAX, SPACE_REMOVALS_MAX,
    STANDING_SNAPSHOTS_MAX, StandingSnapshot, StandingSnapshots, member_keys_digest, ownerless_log,
    place_after,
};
pub use messages::{CommitmentTag, Ephemeral, Nonce, SeqUpdate, Signature, Snapshot, Update};
pub use public_data::{EphemeralPublicData, SnapshotPublicData, UpdatePublicData};
pub use signaling::{
    Admission, CallClientMsg, CallParticipants, CallRefusal, CallServerMsg, PARTICIPANT_CAP,
    Seated, SfuMsg,
};
pub use transcript::SignedTranscript;
pub use version::{CURRENT_VERSION, check_version};
pub use ws::{WireFrame, WsClientMsg, WsServerMsg};

/// The unit tests of the wire types.
#[cfg(test)]
mod tests;
