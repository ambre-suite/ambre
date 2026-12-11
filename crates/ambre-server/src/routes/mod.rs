/// The answer bodies several routes share.
mod answers;
/// The sign-in routes: the provider exchange, the development sign-in and the refresh.
mod auth;
/// The roster of a call.
mod calls;
/// The routes of a space, its channels, their segments and their threads.
mod channels;
/// The routes of the account, a document row and its members.
mod documents;
/// The chain of key links of a document and a rotation with no removal.
mod key_links;
/// The routes of the master keys of an account.
mod keys;
/// The limits of the instance, as the relay answers them to a member.
mod limits;
/// The routes of the media a document holds.
mod media;
/// The routes of an organization, its members and its recovery.
mod orgs;
/// The routes of the read cursors and the activity of a channel.
mod read_cursors;
/// The router of every `/api` route.
mod router;
/// The routes of the settings document of an account.
mod settings;
/// The routes that share a document and rotate its key.
mod share;
/// The routes of the snapshots and deltas a document syncs.
mod sync;

/// The route tests.
#[cfg(test)]
mod tests;

pub use answers::*;
pub use auth::*;
pub use calls::*;
pub use channels::*;
pub use documents::*;
pub use keys::*;
pub use limits::*;
pub use media::*;
pub use orgs::*;
pub use read_cursors::*;
pub use router::api_router;
pub use settings::*;
pub use share::*;
pub use sync::*;
