//! The cell of a collaborator, as the view reads it
//! (`1-Foundations/ambre-spec-presence.md`).

use ambre_core::id::{Id, User};
use ambre_core::{DisplayName, Seq, Validated};

use super::CellPos;

/// The active cell of one live collaborator, on the sheet the view shows.
///
/// No colour: the view derives it from the `Id<User>` through
/// `ambre_draw::peer::peer_color` (`PRESENCE-006`). No serde: it moves by value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCursor {
    /// The author the Sync thread resolved, never read from the sample
    /// (`PRESENCE-003`).
    pub user_id: Id<User>,
    /// What the badge reads: the name of the sample, then the handle of
    /// `user_id` (`PRESENCE-017`).
    pub label: Validated<DisplayName>,
    /// Where the cell stands now.
    pub at: CellPos,
    /// Which cell of theirs this is. It grows when the collaborator moves, and
    /// stays when an edit of the lines carries the cell along.
    pub step: Seq<PeerStep>,
}

/// The cells one collaborator stood on, in order.
pub enum PeerStep {}

impl ambre_core::SeqKind for PeerStep {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PeerStep");
}
