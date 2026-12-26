use ambre_core::FixedBytes;
use ambre_core::{Ms, Payload, TimeSpan};
use ambre_protocol::messages::Signature;

use super::*;
use crate::pipeline::UpdateFrame;
use crate::rekey::SentFrame;

use members_answer::{Absence, RelayOpen, absence, roots_vouched};
pub(crate) use members_answer::{
    KeyCheck, MembersAnswer, log_members_failure, members_failure_cause, members_key_via,
};
#[cfg(test)]
pub(crate) use snapshot::OwnWord;
use snapshot::start_past_cap;
pub(crate) use snapshot::{SnapshotUpload, upload_snapshot};
#[cfg(test)]
pub(crate) use snapshot::{Vouch, send_vouch};

/// The life of an open document: its keys, its settle, its creation and its ephemerals.
mod document;
use document::{HoldCause, resend_retry_delay};
#[cfg(test)]
use document::{RESEND_RETRY_BASE, RESEND_RETRY_LIMIT};
/// The tests of an edit or a reopen that races an open or a creation.
#[cfg(all(test, not(target_arch = "wasm32")))]
#[path = "early_tests.rs"]
mod early_tests;
/// The inbound updates: their ingest, their quarantine and the deltas held until a listing vouches.
mod inbound;
/// The members answer an open reads: the key it hands, the check of that key and its failures.
mod members_answer;
/// The open of a document: from the relay off the select loop, or local only.
mod open;
/// The outbound updates: their seal, their send and their resend after a refusal.
mod outbound;
/// The snapshots of a document: their fetch, their check, their vouch and their upload.
mod snapshot;
/// The unit tests of the life of an open document.
#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
