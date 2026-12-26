use crate::error::{AppError, Resource};
use ambre_core::id::{Channel, Document, Id, Session, User};
use rustis::client::Client;
use rustis::commands::{
    GenericCommands, HashCommands, InfoSection, ListCommands, PubSubCommands, ScriptingCommands,
    ServerCommands, SetExpiration, StringCommands,
};
use rustis::resp::RefBulkString;

use crate::oidc::{OidcAuthState, OidcSecret, OidcSecretSinks};

use crate::payload::StoredPayload;

use crate::redis_keys::{
    Clocks, DeadLetter, DocKey, DocumentStateKeys, FlushDirtySet, FlushLock, Gone, Locked,
    PendingKey, Presence, RotationOwed, SeqCounter, Sessions, SnapshotAsked,
};

use ambre_core::{FixedBytes, PublicKey};

use ambre_protocol::messages::{DeltaAuthor, Seq};

use ambre_protocol::ws::{Credential, RefreshToken};

/// Whether a document owes a key rotation, as its mirror holds it
/// (`SRV-123`): the flag the members answer carries too.
pub use ambre_core::RotationDebt;

use ambre_core::{Sec, TimeSpan};

/// The ephemeral state of a call.
mod calls;
pub use calls::{
    CallHold, CallJoin, CallOpening, ChannelCall, announce_join, call_roster, channel_calls,
    claim_channel_call, hold_call, hold_channel_call, join_call, leave_call, release_channel_call,
    seated,
};
/// The sequencer: the clock script, its rebuild and the refusal words it shares.
mod clock;
#[cfg(test)]
#[cfg(feature = "test-helpers")]
pub use clock::CLOCK_AND_SEQ_LUA;
#[cfg(test)]
use clock::clock_refusal;
use clock::{ROTATION_OWED, store_refusal};
pub use clock::{
    claim_snapshot_ask, clock_state_is_cold, current_seq, document_seqs, seed_clock_state,
    verify_clock_and_assign_seq,
};
/// The ephemeral state of a document: presence, sessions, fence and locks.
mod documents;
pub use documents::{
    DocumentFence, doc_presence_remove, doc_presence_update, doc_session_close, doc_session_open,
    document_fence, lift_fence, lock_segment, lock_segment_now, mark_document_gone,
    mirror_rotation_owed, mirror_segment_lock, purge_document_state, seal_folded,
};
/// The deltas waiting for a flush, and the flush lock.
mod pending;
use pending::ACQUIRE_LUA;
pub use pending::{
    LockToken, clear_pending_dirty_if_empty, dirty_pending_keys, get_pending_deltas_map,
    mark_pending_dirty, pending_entries, push_dead_letter, push_poison_entry, release_flush_lock,
    try_acquire_flush_lock,
};
#[cfg(test)]
pub use pending::{Queued, append_pending_delta};
/// The open sockets of each device that subscribed to push.
mod push;
pub use push::{device_is_online, device_offline, device_online};
/// The publishes of the relay on its sharded PubSub channels.
mod publish;
pub use publish::session_ended;
pub use publish::{call_signal, doc_broadcast, members_changed, thread_activity, user_broadcast};
/// The version of the store and the primaries of a cluster.
mod store_version;
#[cfg(test)]
pub use store_version::StoreVersion;
#[cfg(test)]
use store_version::{check_store_version, primary_servers};
pub use store_version::{primaries, require_store_version};
/// The refresh tokens and the sign-in state, the one file that names their sinks (`ARCH-049`).
mod tokens;
pub use tokens::{
    RefreshData, end_unnamed_sessions, oidc_state_set, oidc_state_take, refresh_claim,
    refresh_create, refresh_delete, refresh_get, unnamed_sessions_ended,
};
/// The Lua scripts, run against a live Redis.
#[cfg(test)]
#[cfg(feature = "test-helpers")]
mod lua_tests;
/// The flush lock, the pending deltas and the presence TTL, against a live Redis.
// Redis integration tests for the flush lock, pending-delta map, and per-field
// presence TTL. Gated by the `db` feature (like the other integration tests) so
// they run under `./run_tests.sh db`, not only behind `test-helpers`.
#[cfg(test)]
mod redis_integration_tests;
/// The unit tests of the cluster primaries, the store version and the script refusals.
#[cfg(test)]
mod tests;
