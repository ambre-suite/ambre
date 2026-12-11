use crate::error::AppError;
use ambre_core::FixedBytes;
use ambre_core::id::{
    Channel, Document, Id, Lease, Message, Meta, Org, Segment, Snapshot, Space, User,
};
use sqlx::{PgPool, Row};

// Query functions are split by domain into sibling modules; each reaches the
// shared imports and the private uuid bridges of `decode` via `use super::*`.
// All items are re-globbed so every `db::*` path stays valid.
/// The one read of a call the database answers: its channel's membership.
mod calls;
/// The membership of a channel, its direct messages and its deletion.
mod channel_membership;
/// The queries of a space, its channels, their segments and their threads.
mod channels;
/// The queries of the snapshots and the media of a document.
mod content;
/// The bridges between a stored column and the typed value a row holds.
mod decode;
/// The queries of the delta index, its inline tail and its trim.
mod deltas;
/// The queries of a document row, its creation and its deletion.
mod documents;
/// The queries of the rotation of a document key and its chain of links.
mod key_rotation;
/// How many rows one query may return.
mod limit;
/// The queries of the members of a document and their log.
mod members;
/// The queries of an organization, its members and its recovery.
mod orgs;
/// The queries of the read cursors and the activity of a channel.
mod read_cursors;
/// The retention record and the documents it expires.
mod retention;
/// The leases that finalize and fold a closed segment.
mod segment_leases;
/// The queries of the settings document of a user.
mod settings;
/// The bytes the storage cap counts for an account.
mod storage;
/// The queries of an account, its sign-in and its keys.
mod users;

pub use calls::*;
pub use channel_membership::*;
pub use channels::*;
pub use content::*;
use decode::*;
pub(crate) use decode::{decode_key, id_to_uuid};
pub use deltas::*;
pub use documents::*;
pub use key_rotation::*;
pub use limit::{QueryLimit, clamped_limit};
pub use members::*;
pub use orgs::*;
pub use read_cursors::*;
pub use retention::*;
pub use segment_leases::*;
pub use settings::*;
pub use storage::*;
pub use users::*;

/// The queries of the store against a live database.
#[cfg(test)]
mod tests;
