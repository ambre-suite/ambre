// ambre-murmure/src/logic/runtime/spaces/mod.rs
// ============================================================================
// Murmure spaces (the Murmure spaces and channels specs). This holds the
// space document and its catalogue, the creation and the delete of a
// channel, and the self-join. A space is one document, never an entry of
// `docs`. No key reaches this thread: the
// catalogue key travels sealed, and only the Sync worker opens it.
// ============================================================================

use super::*;

/// The commands of a space and the channels it lists.
mod catalogue;
/// The open, the close and the remote apply of a space, and its channel creation.
mod lifecycle;
/// The members of a space and their presence.
mod members;
/// The channels of a space that wait in the trash.
mod trash;

pub(crate) use lifecycle::{Creating, OpenSpace, Opening};

use lifecycle::NewChannel;
