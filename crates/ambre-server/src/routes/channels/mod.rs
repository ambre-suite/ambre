// ambre-server/src/routes/channels/mod.rs

use ambre_core::Role;

use ambre_core::id::{self, Document, Id, Lease, Message, Meta, Segment, Snapshot, Space, User};

use axum::extract::State;

use axum::http::StatusCode;

use axum::response::IntoResponse;

use std::sync::Arc;

use crate::auth;

use crate::db;

use crate::error::{AppError, Resource};

use crate::extract::{Json, OpaquePathId};

use crate::routes::share::{Expected, checked_entry};

use crate::state::AppState;

use ambre_core::Flag as _;

use ambre_core::{Ms, TimeSpan};

use ambre_protocol::MembershipAct;

#[cfg(test)]
pub use segments::{
    AmendmentsJson, FINALIZE_GRACE, FINALIZE_LEASE, FinalizeLeaseJson, FinalizeSegmentRequest,
    FoldLeaseJson, FoldSegmentRequest, RegisterAmendmentsRequest,
};
pub use segments::{
    finalize_segment, fold_segment, register_amendments, take_finalize_lease, take_fold_lease,
};

#[cfg(test)]
pub use threads::{EraseThreadRequest, EraseThreadsRequest, RegisterThreadRequest, ThreadJson};
pub use threads::{erase_thread, list_thread_erasures, register_thread, thread_receipt};

/// The channel routes: list, create, join, close a segment, delete, and the direct messages.
mod handlers;
pub(crate) use handlers::JoinHeadJson;
use handlers::free_murmure_document;
pub(crate) use handlers::lock_retired_segments;
#[cfg(test)]
pub use handlers::{
    CloseSegmentRequest, ClosedSegmentJson, CreateChannelRequest, CreateDirectMessageRequest,
    DeleteChannelRequest, DirectMemberJson, DirectMessageJson, JoinChannelRequest,
};
#[cfg(test)]
use handlers::{Joinable, joinable};
pub use handlers::{
    close_segment, create_channel, create_direct_message, delete_channel, join_channel,
    join_channel_head, list_channel_documents, list_member_channels, list_space_channels,
};
/// The requests of a direct message: the listing, the accept and the decline.
mod requests;
#[cfg(test)]
pub use requests::DirectRequestJson;
pub use requests::{
    accept_direct_request, decline_direct_head, decline_direct_request, list_direct_requests,
};
/// The routes of a closed segment: its finalize and its fold.
mod segments;
/// The unit tests of the channel routes.
#[cfg(test)]
#[path = "handlers_tests.rs"]
mod tests;
/// The routes of a thread and the erasure of its name.
mod threads;
