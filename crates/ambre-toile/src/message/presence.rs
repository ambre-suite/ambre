//! Presence (`toile-presence`): ephemeral, never persisted and never in the
//! Loro history.

use super::{Slide, StrokePoint};
use ambre_core::id::{Element, Id, User};
use ambre_core::index::Pos;
use kurbo::Point;
use serde::{Deserialize, Serialize};

/// A sample's name, `None` when it carried none or one that breaks the
/// display-name rule. A forged name never drops the cursor it labels.
fn lenient_name<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<ambre_core::Validated<ambre_core::DisplayName>>, D::Error> {
    let name = Option::<String>::deserialize(deserializer)?;
    Ok(name.and_then(|text| ambre_core::Validated::<ambre_core::DisplayName>::parse(&text).ok()))
}

/// One ephemeral presence sample the local peer broadcasts
/// (`toile-presence`): pointer position, current selection, an in-flight
/// stroke, and/or a laser point. All fields are optional so a bare cursor move
/// need not resend the selection. Postcard-encoded into the `SendEphemeral`
/// payload. This payload deliberately carries NO identity. The receiver keys
/// presence off the sender's canonical `Id<User>`, which `ambre-sync` resolves
/// from the authenticated `pub_key`, so a peer cannot spoof another user's
/// cursor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PresencePayload {
    /// The sender's display name, cosmetic and forgeable
    /// (`1-Foundations/ambre-spec-presence.md`, `PRESENCE-004`). It labels a
    /// cursor and decides neither identity, nor colour, nor permission. Both
    /// come from the `Id<User>` the transport resolved. `None` falls back to a
    /// short handle derived from that id. So does a name that breaks the
    /// display-name rule: the sample stays, the name is dropped.
    #[serde(deserialize_with = "lenient_name")]
    pub name: Option<ambre_core::Validated<ambre_core::DisplayName>>,
    /// World-space pointer; `None` means the pointer left the board.
    pub cursor: Option<Point>,
    /// The peer's current selection, drawn as halos. Empty = nothing selected.
    pub selection: Vec<Id<Element>>,
    /// In-flight freehand stroke samples (world space), streamed before the
    /// stroke commits to a `"drawing"` element (`toile-freehand`). `None` =
    /// not drawing.
    pub live_stroke: Option<Vec<StrokePoint>>,
    /// Laser / highlighter point (a momentary, fading trail on the render side,
    /// `toile-presence`). `None` = laser off.
    pub laser: Option<Point>,
    /// The sender's broadcast active slide index while presenting
    /// (`toile-presentation`, "Follow presenter"). `Some(idx)` means the
    /// sender is broadcasting this position; a viewer following the sender adopts
    /// it. `None` = not broadcasting. Purely ephemeral, like every other field
    /// here (the playback position is never CRDT -- see the rejected-decisions
    /// table).
    pub present_slide: Option<Pos<Slide>>,
}

/// A remote peer's latest presence, keyed by the canonical `Id<User>`
/// (`toile-presence`). The UI derives the peer color / name label by
/// hashing `user_id` with the shared cross-app algorithm
/// (`ambre_draw::peer::peer_color`). A collaborator therefore keeps the same
/// color across Prose, Trame and Toile. Emitted as `ToileEvent::PeerPresence`;
/// the render side is `toile-presence`'s overlay pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresenceUpdate {
    pub user_id: Id<User>,
    pub presence: PresencePayload,
}
