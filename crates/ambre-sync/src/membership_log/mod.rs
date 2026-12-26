//! The signed membership log of one document
//! (`ambre-spec-membership.md section 3`).
//!
//! The relay stays the authority on access, and the log lets this client check
//! what it serves. The walk starts at the first entry, which must hash to the
//! anchor the wrapped key carried (`SYNC-104`). It checks each entry against the
//! state the entries before it built, and stops at the first that fails. A row
//! the walk never reached stands on the relay's word alone (`SYNC-103`).

use std::collections::{HashMap, HashSet};

use ambre_bus::MemberStanding;
use ambre_core::id::{Document, Id, User};
use ambre_core::{
    DocumentRank, FixedBytes, KeyId, MemberKeysDigest, PublicKey, Role, Seq, SnapshotDigest,
};
/// The place and the previous digest the next entry of a log takes. An
/// update carries it too (`SYNC-206`), so the type lives on the wire.
pub(crate) use ambre_protocol::LogHead;
use ambre_protocol::error::SerializationError;
use ambre_protocol::membership::ENTRY_SIGNATURE_LEN;
use ambre_protocol::messages::DeltaAuthor;
use ambre_protocol::{
    EntryDigest, LogPlaces, MembershipAct, MembershipEntry, Signature, place_after,
};
use ed25519_dalek::SigningKey;

#[cfg(test)]
pub(crate) use sign::sign_capped;
#[cfg(test)]
use sign::sign_one;
pub(crate) use sign::{Draft, Marks, decode, encode, sign, sign_channel_capped};
#[cfg(test)]
use walk::signed_by;
use walk::{key_held_elsewhere, proves};
use writers::{CapsByDocument, Lifted, Standing, WriterSpan};
pub(crate) use writers::{Confirmers, Writers};

/// The membership log: its rules, its walk state and what a valid walk proves.
mod log;
#[cfg(test)]
pub(super) use log::MemberKeys;
use log::{Closed, Held, writing_rank};
pub(super) use log::{
    CommittedCopy, LinkSigners, LinkStanding, Log, LogRule, NamedKey, Root, SelfJoinRule,
    ServedHeads, SpaceWord, WriterHistory, digest, no_self_join, public_channel_self_join,
};
/// The entries this client signs, and their encoding on the wire.
mod sign;
/// The unit tests of the membership log and its walk.
#[cfg(test)]
#[path = "log_tests.rs"]
pub(crate) mod tests;
/// The walk of the log: each entry checked against the state the entries before it built.
mod walk;
/// The keys a walk grants: the writers of the deltas, their caps, and the confirmers of a snapshot.
mod writers;
