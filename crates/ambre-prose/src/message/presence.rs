//! The presence sample of a cursor: the local position, its wire payload, and
//! the cursor of a remote peer (`1-Foundations/ambre-spec-presence.md`).

use super::axes::DocChar;
use super::block::BlockId;
use ambre_core::id::{Id, User};
use ambre_core::index::Pos;
use serde::{Deserialize, Serialize};

// =============================================================================
// Presence (`1-Foundations/ambre-spec-presence.md`)
// =============================================================================

/// Where a caret is on this replica: the block, and the offset resolved
/// against the document this peer holds.
///
/// `offset` is a count of Unicode code points into the named block's body. A
/// command carries the position and the view is handed it. No frame carries
/// it: an offset names another character on a peer that has not applied the
/// same insertions. So the presence sample carries an [`EncodedCursor`]
/// instead (`PROSE-004`). The type derives `serde`, and nothing serializes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorPosition {
    pub block_id: BlockId,
    pub offset: Pos<DocChar>,
    /// The other end of a selection, when the caret has one.
    pub anchor: Option<(BlockId, Pos<DocChar>)>,
}

/// Who hears of the caret of the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CaretAudience {
    /// The peers, which draw it, and the Logic thread.
    Peers,
    /// The Logic thread alone: the opening placed this caret, and the user did
    /// not take it up yet (`PROSE-UI-586`).
    LogicAlone,
}

/// The peer-authored presence sample.
///
/// It carries a position and a self-asserted, cosmetic name, and no user id. The
/// canonical identity is the Sync-resolved one delivered out of band, so a peer
/// cannot forge another user's (`PRESENCE-002`, `PRESENCE-003`).
///
/// **The position is an encoded `loro::Cursor`, never an offset** (`PROSE-004`).
/// An offset names a different character on a peer that has applied an
/// insertion this one has not. A cursor rides the operation it was taken
/// against, so every peer resolves it to the same place once the two converge.
/// The bytes are opaque to this plane, which is why the block is named beside
/// them. A sample whose block this peer does not hold draws no caret
/// (`PROSE-057`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresencePayload {
    /// `None` from a session that has not placed its caret: it says that the
    /// session runs, and no peer draws it (`PROSE-130`).
    pub caret: Option<SampledCaret>,
    pub display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// Where the caret of a presence sample is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampledCaret {
    pub block_id: BlockId,
    pub cursor: ambre_core::Payload<EncodedCursor>,
    /// The other end of a selection, when the caret has one.
    pub anchor: Option<(BlockId, ambre_core::Payload<EncodedCursor>)>,
}

/// The role of a `loro::Cursor` as `Cursor::encode` writes it (`PROSE-004`):
/// `Payload<EncodedCursor>`.
///
/// The bytes are opaque to this plane. Only the engine that holds the document
/// decodes them, and bytes it cannot decode resolve to no caret
/// (`PROSE-057`). Serde sees the bare bytes, and `Debug` prints the length
/// alone.
pub enum EncodedCursor {}

impl ambre_core::PayloadKind for EncodedCursor {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("EncodedCursor");
}

/// One live collaborator's caret, as the view is handed it.
///
/// No colour: the view derives it from the `Id<User>` through
/// `ambre_draw::peer::peer_color`, so a collaborator keeps one colour across
/// Prose, Trame and Toile (`PRESENCE-004`). No serde: it moves by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCursor {
    pub user_id: Id<User>,
    pub display_name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    pub position: CursorPosition,
}
