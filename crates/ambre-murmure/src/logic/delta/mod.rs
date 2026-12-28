//! The authorship check of a segment delta
//! (`features/ambre-spec-murmure-messages.md section 3`).
//!
//! A segment delta travels as a Loro JSON update (`MURMURE-223`), so its
//! operations read with no document. The check runs on each received delta
//! before import. It refuses the whole delta on the first operation its signer
//! had no right to write. Only the peer registry of the segment is read, to
//! learn which user a PeerID stands for (`ambre-spec-op-authorship.md`).

pub(crate) use authorship::{
    Founding, Held, author_in, check, check_amendments, created_messages, created_with_ops,
    peer_unclaimed, range, registered,
};
pub(crate) use binary::{Binary, check_binary};
pub(crate) use import::{
    Arrival, Kept, LeftOut, Rules, binary_by, end_of, import_arrivals, import_kept, verdict,
};

/// The check of each operation against the rules of its signer.
mod authorship;
/// The check of a binary delta on a channel `meta` or a space document.
mod binary;
/// The import of checked deltas and the verdict on each arrival.
mod import;
/// Whether a delta lands whole, and each item it inserts at the end.
mod placing;
/// The `thread` field of a message, and the writes it takes.
mod thread_field;
/// The JSON update of a segment delta, its signer, its refusal and its codec.
mod update;
/// The check of the snapshot the open of a document held back.
mod vouching;

pub(crate) use thread_field::{ThreadField, thread_field};
use thread_field::{names_thread, thread_in};
pub(crate) use vouching::{Checked, vouch};

pub use update::{JSON_SCHEMA_VERSION, JsonUpdate, Refusal, Signer};
pub(crate) use update::{encode, read};

#[cfg(test)]
pub(crate) use update::{TEST_NONCE, forged, waiting_on_a_lost_one};
