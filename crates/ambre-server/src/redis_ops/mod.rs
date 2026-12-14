use crate::error::{AppError, Resource};
use ambre_core::id::{Channel, Document, Id, User};
use rustis::client::Client;
use rustis::commands::{
    GenericCommands, HashCommands, InfoSection, ListCommands, PubSubCommands, ScriptingCommands,
    ServerCommands, StringCommands,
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
pub use calls::*;
/// The sequencer: the clock script, its rebuild and the refusal words it shares.
mod clock;
pub use clock::*;
/// The ephemeral state of a document: presence, sessions, fence and locks.
mod documents;
pub use documents::*;
/// The deltas waiting for a flush, and the flush lock.
mod pending;
pub use pending::*;
/// The publishes of the relay on its sharded PubSub channels.
mod publish;
pub use publish::*;
/// The version of the store and the primaries of a cluster.
mod store_version;
pub use store_version::*;
/// The refresh tokens and the sign-in state, the one file that names their sinks (`ARCH-049`).
mod tokens;
pub use tokens::*;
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
