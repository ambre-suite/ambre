//! The events from `ToileState` to the UI thread.

use super::{
    Body, Broadcast, ClipboardPayload, CommentSummary, CommentThread, DeckView, DisplayElement,
    DisplayViewport, ElementCreation, FindResults, OwnReactions, PresenceUpdate, PresentMode,
    SlideChange, TextPaste, ToileConstruct, ToileError,
};
use ambre_core::Count;
use ambre_core::Elements;
use ambre_core::id::{Connector, Element, Frame, Id, Thread, User};
use kurbo::Rect;
use std::fmt;

/// Which surface asked for a selection aggregate, so the reply can name the
/// request it answers (`TOILE-UI-108`). The Logic thread echoes it back, so the
/// shell and the view each spend only the reply that matches the question they
/// asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatsRequestKind {
    /// The status bar asked for the selection's count and bounds.
    #[default]
    Band,
    /// A fit / zoom-to-selection / frame link asked for bounds to frame.
    Fit,
    /// A find step asked for the focus element's bounds.
    FindFocus,
    /// The camera comes to one element, at the zoom it has: the anchor of a
    /// comment thread, or a slide just added.
    Recentre,
    /// The status bar asked for the count of the whole board, which it shows
    /// while nothing is selected (`TOILE-UI-107`). The ids are empty.
    BoardCount,
}

/// Selection aggregates (`toile-status-bar`): element count + union AABB
/// (world).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionStats {
    pub count: Count<Elements>,
    pub bounds: Option<Rect>,
    pub kind: StatsRequestKind,
}

/// Which pixels of a picture a `RequestMedia` asks for, and a `MediaDecoded`
/// carries (`toile-media`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaResolution {
    /// The thumbnail the document carries inline, at most 256 px a side.
    Thumbnail,
    /// The stored file, fetched from the relay and decoded at most at the sharp
    /// edge (`TOILE-IO-208`).
    Full,
}

/// `Debug` prints the length alone of the speaker notes and of an import
/// failure, which may quote the foreign file. Every other text is the engine's.
#[derive(Clone)]
pub enum ToileEvent {
    ViewportData(DisplayViewport),
    /// Decoded pixels for one media address (`toile-media`), answering a
    /// `RequestMedia`. RGBA8, row-major, `width * height * 4` bytes.
    ///
    /// The thumbnail answers at once, from the document. The stored file
    /// answers later, once fetched and decoded at most at the sharp edge
    /// (`TOILE-IO-035`, `TOILE-IO-208`).
    MediaDecoded {
        hash: ambre_core::Validated<ambre_core::ContentHash>,
        size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
        pixels: ambre_core::Payload<ambre_core::RgbaPixels>,
        resolution: MediaResolution,
    },
    /// A freshly-created element, with the `correlate` token its `CreateElement`
    /// carried (`TOILE-UI-194`). `None` when the create requested no deferred
    /// open.
    ElementCreated {
        id: Id<Element>,
        correlate: Option<ambre_bus::token::Token<ElementCreation>>,
    },
    /// The slide an `AddSlide` made, for the view that asked to show it.
    SlideAdded(Id<Element>),
    /// The arrow this user just drew, which the view selects.
    ConnectorCreated(Id<Connector>),
    /// Result of `CopyElements`: the UI stashes it and may mirror it to the OS
    /// clipboard for cross-tab paste (`toile-clipboard`). It echoes the ticket.
    Clipboard(Option<ambre_bus::CopyTicket>, ClipboardPayload),
    /// The answer to `ReadPastedText`: the text its HTML held, with the looks
    /// a body keeps (`TOILE-UI-510`).
    PastedText(ambre_bus::Token<TextPaste>, Body),
    /// The notes a split made, the one it split first (`TOILE-360`).
    NoteSplit(Vec<Id<Element>>),
    /// The elements a duplicate or a paste of this user just made, a group or a
    /// frame for all it holds (`TOILE-UI-548`).
    Copied(Vec<Id<Element>>),
    /// A group or an ungroup of this user. What stood for `from` on the board
    /// is now `into`: a group for its members, or the members for their group
    /// (`TOILE-UI-546`).
    Regrouped {
        from: Vec<Id<Element>>,
        into: Vec<Id<Element>>,
    },
    SelectionStats(SelectionStats),
    /// The board's content changed, by a local write or a peer's. It carries
    /// nothing: a surface holding data it fetched by request asks again. A
    /// camera move is no change, so a pan never sends it (`TOILE-UI-384`).
    BoardChanged,
    /// Full display data for the requested ids, off-screen included
    /// (`TOILE-UI-070`, `TOILE-UI-134`).
    SelectionData {
        elements: Vec<DisplayElement>,
        /// The requested ids a frame's children list holds, whatever their
        /// box. The menu offers removal from a frame by this, not by geometry
        /// (`TOILE-UI-384`).
        framed: Vec<Id<Element>>,
        /// The requested ids the board no longer holds, a peer's deletion
        /// included. The view drops them from its selection (`TOILE-UI-385`).
        missing: Vec<Id<Element>>,
        /// What the user put on all of them.
        own: OwnReactions,
        /// The elements with a text that the requested groups hold, at any
        /// depth. A control of a text reads them (`TOILE-UI-589`).
        texts: Vec<DisplayElement>,
    },
    /// Every element id on the board, for select-all (`TOILE-UI-033`).
    BoardIds(Vec<Id<Element>>),
    /// Text-search hits + recenter target (`toile-find`). Local view
    /// state, never synced and never an undo item.
    FindResults(FindResults),
    DanglingConnector(Id<Connector>),
    /// The arrows the board just lost, whoever deleted them. The view drops a
    /// selection or a caption editor on one of them. It never reads an arrow's
    /// absence from the culled frame that way, since panning one off screen
    /// is not deleting it (`TOILE-UI-386`, `TOILE-UI-388`).
    ArrowsGone(Vec<Id<Connector>>),
    /// The whole live peer set to render, each entry keyed by the canonical
    /// `Id<User>` (`toile-presence`, `PRESENCE-009`). Ephemeral, never persisted.
    ///
    /// The set, not one peer: the view replaces its mirror with it. A peer who
    /// stopped sending therefore leaves the set, and the overlay pass stops
    /// painting it. No departure signal travels anywhere in the workspace
    /// (`TOILE-UI-075`, `TOILE-185`).
    PeerPresence(Vec<PresenceUpdate>),
    /// Local undo/redo stack availability, driving the chrome affordances
    /// (`toile-undo`).
    UndoState {
        undo: ambre_core::Availability,
        redo: ambre_core::Availability,
    },
    /// The local playback cursor moved to a new slide
    /// (`toile-presentation`). Carries the enriched [`SlideChange`] the
    /// `toile-presentation` camera pass consumes to glide + Smart Animate. Local view state:
    /// emitted by the playback commands, never crosses the wire.
    /// Boxed: the two snapshots and the deck would widen every event of
    /// the channel.
    SlideChanged(Box<SlideChange>),
    /// The viewer entered or left presentation (focus) mode
    /// (`toile-presentation`). Local view state, like
    /// [`SlideChanged`](Self::SlideChanged).
    PresentModeChanged(PresentMode),
    /// This viewer's slide-position broadcast toggle changed
    /// (`toile-presentation`, "Follow presenter"): the presenter panel
    /// reflects it. Local view state.
    PresentBroadcastChanged(Broadcast),
    /// Whether the next show this viewer starts is live, the answer to a
    /// [`SetLiveStart`](super::ToileCommand::SetLiveStart) (`TOILE-UI-494`).
    /// The Live switch of the Present menu draws it.
    LiveStartChanged(Broadcast),
    /// This viewer's follow target changed (`toile-presentation`, "Follow
    /// presenter"). `Some(u)` = now following `u`, `None` = stopped following
    /// (for example after taking control with a manual navigation). Local view
    /// state.
    FollowingChanged(Option<Id<User>>),
    /// A target's reaction set changed (`toile-reactions`): the UI
    /// re-reads the derived count for this target. Emitted on a local `ToggleReaction`; the
    /// derived count is never carried in the CRDT, only recomputed on read.
    ReactionsUpdated(Id<Element>),
    /// A thread changed (`toile-comments`): created, replied to, edited or
    /// resolved. The panel holds no authoritative state, so it re-reads the
    /// thread on this event (`TOILE-UI-023`). The bodies never ride the display
    /// viewport (`TOILE-026`), so the event carries the id alone.
    CommentsUpdated(Id<Thread>),
    /// A thread must take the focus (`toile-comments`): the comment tool just
    /// dropped it, or a click landed on its pin. The panel opens on it.
    CommentThreadOpened(Id<Thread>),
    /// Every thread of the board, in id order (`toile-comments`): the answer to
    /// a `ReadComments { thread: None }`. A thread whose anchor element is gone
    /// is in it, because the discussion outlives the drawing
    /// (`TOILE-FEAT-016`).
    CommentList(Vec<CommentSummary>),
    /// One whole thread, bodies included (`toile-comments`): the answer to a
    /// `ReadComments { thread: Some(..) }`. This is the only path a message body
    /// takes to the UI (`TOILE-205`).
    CommentThreadData(CommentThread),
    /// The board's frames, deck first: the answer to a
    /// [`ReadDeck`](super::ToileCommand::ReadDeck). Goes straight to the deck panel's
    /// signals, which are the panel's only source (`toile-presentation`).
    /// Boxed: its three lists would widen every event of the channel.
    DeckData(Box<DeckView>),
    /// The shared deck changed under this viewer (`toile-presentation`): a
    /// local write reordered it, or a deleted frame left it. The panel holds no
    /// authoritative state, so it re-reads on this event.
    DeckChanged,
    /// The speaker notes of the slide on screen changed under this viewer: a
    /// peer wrote into them, or a history step did (`TOILE-UI-316`). Carries
    /// the whole note, because the presenter panel's editor holds a body and
    /// not a position. Emitted only when the text actually differs.
    NotesChanged {
        frame: Id<Frame>,
        notes: String,
    },
    /// A picture of one slide, the answer to a
    /// [`PictureSlides`](super::ToileCommand::PictureSlides) (`TOILE-UI-495`).
    /// The bytes are a PNG file, drawn from the board as the show paints it.
    SlidePicture {
        frame: Id<Frame>,
        size: super::SlidePictureSize,
        theme: super::PageTheme,
        png: ambre_core::Payload<ambre_client_core::FileBytes>,
    },
    /// The shared answer of an import or an export (`INTEROP-001`). A
    /// finished import carries what landed and what the converter left behind,
    /// as one undo item; a running one reports each slice (`TOILE-IO-028`). A
    /// finished export carries the file, which the UI thread turns into a
    /// browser download (`TOILE-IO-085`), and what the format could not express
    /// (`TOILE-IO-025`). A conversion that produced nothing leaves the board as
    /// it was and says why.
    Interop(ambre_bus::interop::InteropAnswer<ToileConstruct>),
    /// A newer client wrote the board, and the gate refused it whole
    /// (`SCHEMA-008`). Nothing reached the state, and the board on screen is the
    /// one the user already had open. Carries the refusal, whose words the
    /// view makes. A refusal nobody explains looks exactly like a board that
    /// simply failed to load.
    DocumentRefused(ambre_core::SchemaRefusal),
    /// The reader could not decode at least one record in the board, and it drew
    /// that record with its default style instead (`SCHEMA-003`). A fact rather
    /// than a count: every later read meets the same unreadable register again.
    /// Any number here would therefore measure how often the board redrew,
    /// nothing more.
    UndecodableRecords,
    Error(ToileError),
}

impl fmt::Debug for ToileEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use ambre_core::RedactedChars;
        macro_rules! tuple {
            ($name:literal, $value:expr) => {
                f.debug_tuple($name).field($value).finish()
            };
        }
        match self {
            Self::ViewportData(viewport) => tuple!("ViewportData", viewport),
            Self::MediaDecoded {
                hash,
                size,
                pixels,
                resolution,
            } => f
                .debug_struct("MediaDecoded")
                .field("hash", hash)
                .field("size", size)
                .field("pixels", pixels)
                .field("resolution", resolution)
                .finish(),
            Self::ElementCreated { id, correlate } => f
                .debug_struct("ElementCreated")
                .field("id", id)
                .field("correlate", correlate)
                .finish(),
            Self::SlideAdded(id) => f.debug_tuple("SlideAdded").field(id).finish(),
            Self::ConnectorCreated(id) => f.debug_tuple("ConnectorCreated").field(id).finish(),
            Self::NoteSplit(notes) => tuple!("NoteSplit", notes),
            Self::Copied(ids) => tuple!("Copied", ids),
            Self::Regrouped { from, into } => f
                .debug_struct("Regrouped")
                .field("from", from)
                .field("into", into)
                .finish(),
            Self::Clipboard(ticket, payload) => f
                .debug_tuple("Clipboard")
                .field(ticket)
                .field(payload)
                .finish(),
            Self::PastedText(token, body) => f
                .debug_tuple("PastedText")
                .field(token)
                .field(body)
                .finish(),
            Self::SelectionStats(stats) => tuple!("SelectionStats", stats),
            Self::BoardChanged => f.write_str("BoardChanged"),
            Self::SelectionData {
                elements,
                framed,
                missing,
                own,
                texts,
            } => f
                .debug_struct("SelectionData")
                .field("elements", elements)
                .field("framed", framed)
                .field("missing", missing)
                .field("own", own)
                .field("texts", texts)
                .finish(),
            Self::BoardIds(ids) => tuple!("BoardIds", ids),
            Self::FindResults(results) => tuple!("FindResults", results),
            Self::DanglingConnector(id) => tuple!("DanglingConnector", id),
            Self::ArrowsGone(ids) => tuple!("ArrowsGone", ids),
            Self::PeerPresence(peers) => tuple!("PeerPresence", peers),
            Self::UndoState { undo, redo } => f
                .debug_struct("UndoState")
                .field("undo", undo)
                .field("redo", redo)
                .finish(),
            Self::SlideChanged(change) => tuple!("SlideChanged", change),
            Self::PresentModeChanged(mode) => tuple!("PresentModeChanged", mode),
            Self::PresentBroadcastChanged(broadcast) => {
                tuple!("PresentBroadcastChanged", broadcast)
            }
            Self::LiveStartChanged(broadcast) => tuple!("LiveStartChanged", broadcast),
            Self::FollowingChanged(user) => tuple!("FollowingChanged", user),
            Self::ReactionsUpdated(target) => tuple!("ReactionsUpdated", target),
            Self::CommentsUpdated(thread) => tuple!("CommentsUpdated", thread),
            Self::CommentThreadOpened(thread) => tuple!("CommentThreadOpened", thread),
            Self::CommentList(threads) => tuple!("CommentList", threads),
            Self::CommentThreadData(thread) => tuple!("CommentThreadData", thread),
            Self::DeckData(deck) => tuple!("DeckData", deck),
            Self::DeckChanged => f.write_str("DeckChanged"),
            Self::NotesChanged { frame, notes } => f
                .debug_struct("NotesChanged")
                .field("frame", frame)
                .field("notes", &RedactedChars::of(notes))
                .finish(),
            Self::SlidePicture {
                frame,
                size,
                theme,
                png,
            } => f
                .debug_struct("SlidePicture")
                .field("frame", frame)
                .field("size", size)
                .field("theme", theme)
                .field("png", png)
                .finish(),
            Self::Interop(event) => tuple!("Interop", event),
            Self::DocumentRefused(refusal) => tuple!("DocumentRefused", refusal),
            Self::UndecodableRecords => f.write_str("UndecodableRecords"),
            Self::Error(error) => tuple!("Error", error),
        }
    }
}
