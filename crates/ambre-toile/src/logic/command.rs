//! Toile IPC contract and the data-oriented display structures.
//!
//! The command / event / display types themselves live in the message
//! vocabulary (`crate::message`), which the Logic runtime carries as
//! `AppCommand::Toile` and `AppEvent::Toile`. This module re-exports them
//! (keeping the engine's `crate::logic::command::...` paths) and adds the one
//! engine-local type: [`ToileOutcome`].
//!
//! **Outcome shape.** [`ToileOutcome`] mirrors `TrameOutcome`, which likewise stays
//! in `ambre-trame`, not `ambre-bus`. It returns raw CRDT / ephemeral bytes. The
//! `ambre-logic` dispatcher wraps them into `SyncCommand`s with the owning
//! `document_id`, which the standalone engine does not hold. Same division of labour
//! as Trame.

pub use crate::message::{
    BoolOp, Broadcast, ClipBytes, ClipConnector, ClipElement, ClipFile, ClipMembership,
    ClipPicture, ClipSlot, ClipValue, ClipboardPayload, CommentAnchor, CommentMessage, CommentPin,
    CommentSummary, CommentThread, DeckFrame, DeckView, DisplayConnector, DisplayElement,
    DisplayGeom, DisplayNode, DisplayViewport, ElementCreation, End, FindOptions, FindResults,
    ImportSlot, InitContent, MediaRef, PlaybackState, PresencePayload, PresenceUpdate,
    PresentFocus, PresentMode, Reaction, ReactionCounts, ReactionKind, SelectionStats, Slide,
    SlideChange, SlidePosition, Sources, StatsRequestKind, TextDelta, ThreadMessage, ToileCommand,
    ToileError, ToileEvent, Viewport, ZOrder, ZTarget,
};
pub use ambre_bus::rest::Request;
use ambre_core::Seq;

// -----------------------------------------------------------------------------
// Outcome -- engine-local, like `TrameOutcome`.
// -----------------------------------------------------------------------------

/// A Logic->Sync service-plane request a Toile command needs to make
/// (`toile-media`). Toile allocates the [`Request`] id, owning the correlation so
/// it can match the answering `RestEvent` back to a pending import. The
/// `ambre-logic` dispatcher supplies the `document_id` and lowers this to a
/// `RestCommand`. Toile never constructs a `RestCommand` nor knows its own
/// `Id<Document>`, the same division of labour as the CRDT delta in
/// [`ToileOutcome::update`].
#[derive(Debug)]
pub enum ToileRequest {
    UploadMedia {
        id: Seq<Request>,
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
    DownloadMedia {
        id: Seq<Request>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },
    /// A picture the images module decodes on the converter thread. It is the
    /// thumbnail of a picture dropped on the board, since Main links no
    /// picture decoder (`TOILE-IO-131`). Or it is a stored file shown at full
    /// resolution (`TOILE-IO-208`). Answered through
    /// `ToileState::handle_decoded`, never by the relay.
    DecodePicture {
        id: Seq<Request>,
        request: ambre_convert::Conversion,
    },
}

/// Result of processing a [`ToileCommand`]: display events for the UI plus
/// optional CRDT / ephemeral byte payloads the dispatcher forwards to Sync.
pub struct ToileOutcome {
    pub display: Vec<ToileEvent>,
    /// Binary CRDT delta (`ExportMode::Updates`) to encrypt and broadcast.
    pub update: Option<ambre_core::Payload<ambre_core::DeltaBytes>>,
    /// Ephemeral (presence) payload to encrypt and broadcast.
    pub ephemeral: Option<ambre_core::Payload<ambre_core::EphemeralBytes>>,
    /// Service-plane requests to lower into `RestCommand`s (`toile-media`).
    /// Empty for every command except an import that carries media.
    pub requests: Vec<ToileRequest>,
}

impl ToileOutcome {
    pub fn display_only(display: Vec<ToileEvent>) -> Self {
        Self {
            display,
            update: None,
            ephemeral: None,
            requests: Vec::new(),
        }
    }

    /// An outcome that only broadcasts a presence sample: no display
    /// event and no CRDT delta. The local cursor is drawn by the UI itself, so a
    /// `Presence` command produces nothing for the local UI to repaint.
    pub fn ephemeral_only(ephemeral: ambre_core::Payload<ambre_core::EphemeralBytes>) -> Self {
        Self {
            display: Vec::new(),
            update: None,
            ephemeral: Some(ephemeral),
            requests: Vec::new(),
        }
    }

    /// An outcome with local display events plus an optional ephemeral and no
    /// CRDT delta. Used by the playback commands when "Follow presenter"
    /// broadcasting is on. The local `SlideChanged` repaints this viewer, while
    /// the ephemeral carries the active index to followers.
    pub fn display_and_ephemeral(
        display: Vec<ToileEvent>,
        ephemeral: Option<ambre_core::Payload<ambre_core::EphemeralBytes>>,
    ) -> Self {
        Self {
            display,
            update: None,
            ephemeral,
            requests: Vec::new(),
        }
    }
}
