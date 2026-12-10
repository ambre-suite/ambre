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
/// The queries of a space, its channels, their segments and their threads.
mod channels;
/// The queries of the content of a document: snapshots, deltas and media.
mod content;
/// The bridges between a stored column and the typed value a row holds.
mod decode;
/// The queries of a document row, its creation and its deletion.
mod documents;
/// How many rows one query may return.
mod limit;
/// The queries of the members of a document and the rotation of its key.
mod members;
/// The queries of an organization, its members and its recovery.
mod orgs;
/// The queries of the read cursors and the activity of a channel.
mod read_cursors;
/// The queries of the settings document of a user.
mod settings;
/// The queries of an account, its sign-in and its keys.
mod users;

pub use calls::*;
pub use channels::*;
pub use content::*;
use decode::*;
pub(crate) use decode::{decode_key, id_to_uuid};
pub use documents::*;
pub use limit::{QueryLimit, clamped_limit};
pub use members::*;
pub use orgs::*;
pub use read_cursors::*;
pub use settings::*;
pub use users::*;

/// The queries of the store against a live database.
#[cfg(test)]
mod tests;
