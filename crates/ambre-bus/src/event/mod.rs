//! `LogicEvent` - events sent from the Sync thread to the Logic thread.
//!
//! Two groups:
//! - [`LogicEvent::Rest`] -- a [`RestEvent`] service response answering an earlier
//!   [`SyncCommand::Rest`], echoing its [`Request`]. Forwarded verbatim to the
//!   UI (with a small Logic hook, for example `DocumentCreated` records the doc type).
//! - **Server push & errors** -- unsolicited notifications (CRDT deltas,
//!   connection status, member revocation, meeting participants...) and failures
//!   (`AuthError` / `ApiError` / `SetupRequired` / `UpdateRequired`). No originating request, so no
//!   request id; each is handled explicitly by the Logic thread (apply CRDT,
//!   mutate state, ...).
//!
//! [`SyncCommand::Rest`]: crate::SyncCommand::Rest

use serde::{Deserialize, Serialize};

use crate::sync_warning::SyncWarningCode;
use crate::{
    ChannelDocument, DocType, DocumentActivity, MemberInfo, Request, RestEvent, Role,
    SealedChannelKey,
};
use ambre_core::id::{
    Channel, Document, Id, Lease, Meeting, Message, Segment, Snapshot, Space, User,
};
use ambre_core::{ApiFailure, FixedBytes, Relay, Seq, SessionNonce};
use ambre_core::{Ms, TimeSpan};

/// The relay's answers a [`LogicEvent`] carries: removals, leases, verdicts.
mod answers;
/// The REST call a failure or an answer names: [`ApiRequest`].
mod api_request;
/// An opened update and the segment a close moves to.
mod delta;
/// Where the membership log of a document stood: [`KeptLog`].
mod kept_log;
/// The event the Sync thread sends the Logic thread: [`LogicEvent`].
mod logic_event;

pub use api_request::ApiRequest;

pub use ambre_client_core::failure::{AuthFailure, OpenFailure, PassphraseVerdict};

pub use answers::{ChannelRemoval, FoldAnswer, LeaseAnswer, SnapshotPurpose, SnapshotVerdict};
pub use delta::{SignedDelta, Successor};
pub use kept_log::{KeptLog, KeptLogRow};
pub use logic_event::LogicEvent;

/// The unit tests of this module.
#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
