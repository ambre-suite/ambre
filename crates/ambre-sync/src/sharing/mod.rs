// ambre-sync/src/sharing/mod.rs

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::{
    ApiFailure, ApiRequest, ChannelDocumentKind, LogicEvent, MemberInfo, Request, Role,
};
use ambre_core::id::{Channel, Document, Id, Message, Segment, Space, User};
use ambre_core::{FixedBytes, RefusalCode, Signature};
use ambre_core::{LocalFailure, Seq};
use ambre_crypto::DocumentKey;
use ambre_protocol::messages::DeltaAuthor;
use ambre_protocol::{EntryDigest, MembershipAct};
use ed25519_dalek::SigningKey;
use serde::Serialize;
use serde::de::DeserializeOwned;
use x25519_dalek::StaticSecret;

use crate::error::{Part, SyncError};
use crate::http;
use crate::key_vouch::{AnchoredLog, Footing};
use crate::membership_log::{self, Draft, Log, LogHead, LogRule, Marks};
use crate::{LogicSink, SyncEvent};

pub(crate) use invite::{
    FetchInviteeKeyParams, FetchMemberKeyParams, InviteParams, InviteeName, fetch_invitee_key_task,
    fetch_member_key_task, invite_task,
};
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) use listing::{CallLogParams, call_log_task, call_roster_task};
pub(crate) use listing::{ListMembersParams, list_members_task};
pub(crate) use revoke::{
    Applied, ChannelLeaveParams, LeaveParams, RevokeParams, Written, leave_channel_task,
    leave_document, leave_task, revoke_task,
};
pub(crate) use revoke::{ROTATION_TRIES, RotationTries};
use rotation::link_to;
pub(crate) use rotation::{
    RoleChangeParams, RotateChannelParams, SettleParams, role_change_task, rotate_channel_task,
    settle_task,
};
pub(crate) use segments::{
    AmendmentsParams, SegmentCloseParams, ThreadParams, ThreadStep, amendments_task,
    close_segment_task, fresh_needed, thread_task,
};

/// The wraps, the served log, the walks, the directory and the role.
mod directory;
#[cfg(test)]
use directory::entry_at;
pub(super) use directory::{
    Author, Creation, GlooHttp, OwnKeys, Recipient, RemovalEntries, ShareHttp,
    build_invite_request, creation, map_members, own_exchange_key, own_member_keys, own_role,
    presence_directory_under, rotate_entries_for, served_log, served_log_under, unwrap_own,
    walk_from_footing, wrap_for,
};
use directory::{advanced, api_error, entry_after, entry_at_channel_capped, failed};
#[cfg(test)]
pub(super) use directory::{
    mldsa_hex, presence_directory, test_member_keys, test_post_quantum, test_signing,
    walk_served_under, wrap_anchored_b64, xwing_hex,
};
pub(crate) use space::OpenCopies;
/// The invite of a member, and the fetch of the keys an invite or a member needs.
mod invite;
/// The readings of who is in a document or a call: its members, its call log and its roster.
mod listing;
/// The removal of a member: a revoke by an owner, or a leave of a document or a channel.
mod revoke;
/// The settle of a rotation a document owes, a role change, and the rotation of a channel.
mod rotation;
/// The tasks of a Murmure channel: a segment close, its amendments and a thread.
mod segments;
/// The channels a removal from their space signs for.
mod space;
/// The unit tests of the wraps, the walks and the directory.
#[cfg(test)]
#[path = "directory_tests.rs"]
mod tests;
