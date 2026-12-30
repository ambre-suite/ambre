//! UI-bound protocol -- messages addressed to the UI Thread from the Logic thread.
//!
//! Holds the [`UiEvent`] envelope (Logic thread -> UI Thread), generic over
//! the document event it carries. Each application declares its own event enum
//! and display types in its crate (`BUS-032`), and the Logic runtime declares
//! `AppEvent`, the closed sum over them. The launcher projects a view's own
//! event out of the sum through [`crate::Embed`].
//!
//! Carried over a `conduit` queue in shared memory -- typed Rust values by move,
//! no serialization. The symmetric UI -> Logic direction (commands) lives in
//! [`crate::logic`].
//!
//! # Three planes, one envelope
//! - **Content** ([`UiEvent::Viewport`] / [`UiEvent::Presence`]): typed
//!   document events computed by the Logic thread, routed by `Id<Document>`.
//! - **Service** ([`UiEvent::Rest`]): a [`RestEvent`] response forwarded from
//!   [`crate::LogicEvent::Rest`], echoing the originating [`Request`].
//! - **Push & status** (`ConnectionStatus`, `SyncWarning`, `MemberRevoked`,
//!   channel push, `AuthError`, `ApiError`, `FatalError`, `SetupRequired`,
//!   `UpdateRequired`): unsolicited.

use crate::sync_warning::SyncWarningCode;
use crate::{
    ChannelActivity, ChannelPlane, DocType, Embed, MemberChannel, NoChannels, PlaneOf, Request,
    RestEvent, Role,
};
use ambre_core::id::{Channel, Document, Id, Message, Segment, Space, User};
use std::convert::Infallible;

// -----------------------------------------------------------------------------
// UiEvent -- Logic thread -> UI Thread
// -----------------------------------------------------------------------------

ambre_core::define_flag! {
    /// Whether a new message names this user or the channel, as its sealed
    /// summary says (the Murmure notifications spec).
    pub enum MentionState {
        /// The message names neither this user nor the channel.
        Unmentioned,
        /// The message names this user or the channel.
        Mentioned,
    }
}

pub use ambre_client_core::failure::FatalCause;

/// Message sent from the Logic thread to the UI Thread.
///
/// `E` is the document event `Viewport` and `Presence` carry. A receiver that
/// takes none leaves it at [`Infallible`].
#[derive(Debug, Clone)]
pub enum UiEvent<E = Infallible, P: ChannelPlane = NoChannels> {
    // -- Content plane ---------------------------------------------------------
    /// Display event produced in response to a document command
    /// (for example a viewport scroll) or a spontaneous refresh after a remote CRDT
    /// update. The UI Thread routes `event` to the view owning
    /// `document_id`.
    Viewport { document_id: Id<Document>, event: E },

    /// Decrypted collaborator presence event (cursor position, selection, ...).
    Presence { document_id: Id<Document>, event: E },

    // -- Service plane (relayed request/response) ------------------------------
    /// A [`RestEvent`] response, echoing the originating [`Request`] so the UI
    /// can route it to the call-site that issued the [`crate::RestCommand`].
    /// `None` for an answer no request asked for.
    Rest {
        id: Option<ambre_core::Seq<Request>>,
        evt: RestEvent,
    },

    // -- Connection / status (server push) -------------------------------------
    /// WebSocket connection status for a document (online / offline indicator).
    ConnectionStatus {
        document_id: Id<Document>,
        connected: ambre_core::LinkState,
    },

    /// The link of the session's socket to the relay, apart from any
    /// document. The home reads it, since it opens none (`CHROME-528`).
    RelayLink { connected: ambre_core::LinkState },

    /// The activity of a document not held in memory, for its badge
    /// (`RESID-014`). A reopen replaces it with the counts the document holds
    /// (`RESID-011`).
    Activity {
        document_id: Id<Document>,
        counters: ambre_core::activity::ActivityCounters,
    },

    /// Initial hydration of a freshly opened document is complete (snapshot, if
    /// any, already applied). The UI dismisses its document-loading overlay.
    /// Fires once per open, including for empty/brand-new documents.
    /// Carries this client's own role so the UI can withhold editing
    /// affordances on a read-only document (`architecture`).
    DocumentReady {
        document_id: Id<Document>,
        role: Role,
    },

    /// The role of this client on an open document changed (`BUS-051`).
    DocumentRole {
        document_id: Id<Document>,
        role: Role,
    },

    /// This build shows nothing of an open document, whether the bytes came
    /// from the device or from the relay (`BUS-069`). Told once its reading is
    /// settled: a refused copy of the device alone says nothing, since the
    /// relay may serve one this build reads.
    DocumentRefused {
        document_id: Id<Document>,
        refusal: ambre_core::SchemaRefusal,
    },

    /// A document told as refused opens again, since the copy of the device
    /// holds what the relay could not show (`BUS-072`). `DocumentReady`
    /// follows, or another refusal.
    DocumentReopens { document_id: Id<Document> },

    /// Whether the edits of this user on an open document leave for the relay
    /// changed. `role` is the one the relay gives them, which says whether a
    /// reload could send what waits (`BUS-070`).
    Sending {
        document_id: Id<Document>,
        sending: crate::Sending,
        role: Role,
    },

    /// Non-fatal sync warning (quarantine overflow, decrypt failure, ...).
    SyncWarning {
        document_id: Id<Document>,
        code: SyncWarningCode,
    },

    /// A member was revoked and key rotation is complete (server-initiated).
    MemberRevoked {
        document_id: Id<Document>,
        revoked_user_id: Id<User>,
    },

    /// A document entered or left the trash, or is erased. A page on it says
    /// so, and the lists of the home are stale (`CHROME-655`).
    DocumentTrash {
        document_id: Id<Document>,
        state: crate::rest::TrashState,
    },

    /// The collaborators with a session open on a document, sorted by id.
    /// It is the whole set its presence knows, which the header adopts whole
    /// (`CHROME-264`, `PRESENCE-009`). Ephemeral, like presence itself.
    Peers {
        document_id: Id<Document>,
        peers: Vec<Id<User>>,
    },
    /// The face of a user's avatar, decoded for a canvas, or `None` to draw
    /// their initials again (`PROFILE-003`). The Logic thread answers a
    /// [`LogicCommand::DecodeFace`](crate::LogicCommand::DecodeFace) with
    /// it, and the page sends `None` for a picture its user removed.
    Face {
        user_id: Id<User>,
        face: Option<crate::AvatarFace>,
    },

    /// A document was just shared with this user (server-initiated). The UI
    /// refreshes its document list so the new document appears without a reload,
    /// and notifies the user.
    DocumentShared {
        document_id: Id<Document>,
        doc_type: DocType,
    },

    // -- Channels (Murmure) -- real-time push -----------------------------------
    /// What an open channel's engine tells its view (`BUS-027`): typed, never
    /// an opaque payload (`BUS-028`).
    Channel {
        channel_id: Id<Channel>,
        event: P::Event,
    },

    /// Which channels hold something new: the relay's answer at start, or a
    /// channel just read (the Murmure unread spec). A channel absent here keeps the
    /// mark the view last drew for it.
    ChannelActivity { channels: Vec<ChannelActivity> },

    /// Every channel of the user is read, as the relay holds it. The marks came
    /// just before.
    EverythingRead,

    /// Another member wrote a message in a channel, as its sealed summary
    /// says (the Murmure notifications spec). `mention` is `Mentioned` when
    /// the summary names this user or the channel. The view decides whether it
    /// notifies: it alone knows the direct messages and what is on screen.
    /// `message` names the message and its segment when the channel is open.
    /// A closed channel is counted by the relay alone, so it names none.
    NewMessage {
        channel_id: Id<Channel>,
        mention: MentionState,
        message: Option<(Id<Segment>, Id<Message>)>,
    },

    /// Another member posted a call message, or wrote an end into one, and
    /// its sealed summary carries the cue (the Murmure calls spec, the ring).
    /// The view decides whether the page rings. It alone knows the direct
    /// messages and the clock.
    CallCue {
        channel_id: Id<Channel>,
        cue: crate::CallCue,
    },

    /// Every channel and every space this user is a member of, whole. It
    /// comes at start, and again each time the relay adds the user to one.
    /// None of them is open. `names` holds the name each named channel shows
    /// before it opens, and `peers` the other members of each direct message.
    MemberChannels {
        channels: Vec<MemberChannel>,
        spaces: Vec<Id<Space>>,
        names: Vec<crate::ChannelName>,
        peers: Vec<crate::DirectPeers>,
    },

    /// The answer to [`crate::LogicCommand::SearchMessages`]: one entry per
    /// open channel, each stating the segments it covered. A query with no
    /// word answers no channel.
    MessageSearch {
        query: ambre_core::Validated<ambre_core::SearchQuery>,
        channels: Vec<P::Matches>,
    },

    /// What an open space tells its view: its catalogue, and the outcome of
    /// a creation or a join.
    Space {
        space_id: Id<Space>,
        event: P::SpaceEvent,
    },

    /// The outcome of a direct message request, under the channel id the
    /// request minted.
    DirectMessage {
        requested: Id<Channel>,
        event: P::DirectEvent,
    },

    // -- Errors & warnings -----------------------------------------------------
    /// A document could not open, and nothing of it is held. The UI ends its
    /// loading screen and tells the user (`ambre-spec-message-bus.md`,
    /// `BUS-030`).
    DocumentOpenFailed {
        document_id: Id<Document>,
        cause: crate::OpenFailure,
    },

    /// Authentication error: a wrong passphrase, a corrupted vault or a failed
    /// request.
    AuthError { cause: crate::AuthFailure },

    /// REST or WebSocket operation error.
    ///
    /// `request` identifies the originating command so the UI Thread can correlate the
    /// error to the triggering action. `failure` says whether the relay answered, with
    /// what status and code, or whether the request failed on this device. `id` echoes the originating [`Request`] when the
    /// failed command carried one, so a UI-issued request can be matched to its failure. It
    /// is `None` for a spontaneous error.
    ApiError {
        id: Option<ambre_core::Seq<Request>>,
        request: crate::ApiRequest,
        failure: ambre_core::ApiFailure,
    },

    /// The new key of `document_id` could not be wrapped for `members` after a
    /// revocation: they lost the document (`SYNC-043`).
    KeyNotShared {
        document_id: Id<Document>,
        members: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    },

    /// Unrecoverable failure in a worker thread -- the application cannot continue and the
    /// UI should display a terminal error screen.
    ///
    /// This is the **graceful** path: a thread that detects an unrecoverable condition
    /// emits this before exiting. The **ungraceful** path is a panic, which is
    /// `panic=abort` under multi-threaded WASM, and it never reaches a receiver at all.
    /// Nothing is dropped, so the sender leaks in shared memory and the queue reads empty
    /// rather than disconnected. That path goes through the page's fatal hook instead
    /// (`ambre-spec-architecture.md`, `ARCH-008`).
    FatalError { cause: FatalCause },

    /// The relay refused a request or the socket because the account still owes
    /// its key setup. It calls for the setup, not for an error screen. Nothing
    /// is retried until the keys are stored (`ambre-spec-sync.md`, `SYNC-134`).
    SetupRequired,

    /// The relay speaks a newer wire version than this build. It calls for a
    /// reload onto the new client, not for an error (`ambre-spec-sync.md`, `SYNC-137`).
    UpdateRequired,

    /// The settings of the account, read whole whenever one changes, here or
    /// on another device (`SETTINGS-012`). The view applies them, and writes
    /// the boot hint of the device from them (`SETTINGS-029`). In a box, so
    /// no other event of the queue takes their room.
    SettingsChanged {
        settings: Box<ambre_client_core::UserSettings>,
    },

    /// The document the launcher asked for is created, and the local store
    /// holds its first state (`BUS-047`). The launcher opens it now.
    Created {
        document_id: Id<Document>,
        doc_type: DocType,
    },

    /// The document the launcher asked for could not be stored. The launcher
    /// shows an error and opens nothing (`BUS-048`).
    CreateFailed { doc_type: DocType },

    /// The copy asked for under `id` ended. The relay holds the whole document
    /// named here (`DUP-001`), or nothing of it is left (`DUP-007`).
    Duplicated {
        id: crate::Seq<crate::Request>,
        outcome: Result<Id<Document>, DuplicateFailure>,
    },

    /// What the versions of `document_id` answer (`ambre-spec-versions.md`).
    Versions {
        document_id: Id<Document>,
        event: crate::VersionAnswer,
    },
}

/// Why a copy failed. The view makes its words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicateFailure {
    /// The relay refused a request of the copy, or did not answer.
    Relay(crate::ApiFailure),
    /// The storage of the user is full.
    StorageFull,
    /// This device cannot read the source, or cannot write the copy.
    Unreadable,
}

impl<E, P: ChannelPlane> UiEvent<E, P> {
    /// The `Id<Document>` this event is addressed to, for the per-document fan-out a nested
    /// `doc_embed` needs (`architecture` / `toile-embeds`). A Toile embedding another
    /// document owns a child view, whose Logic->UI stream must be demultiplexed out of the
    /// single shared queue. Only the variants a *view* consumes carry a routing id.
    /// Service-plane and app-global events (`Rest`, `DocumentShared`, channel push,
    /// errors, `FatalError`) return `None` and stay on the top-level path.
    pub fn routed_document_id(&self) -> Option<Id<Document>> {
        match self {
            UiEvent::Viewport { document_id, .. }
            | UiEvent::Presence { document_id, .. }
            | UiEvent::ConnectionStatus { document_id, .. }
            | UiEvent::DocumentReady { document_id, .. }
            | UiEvent::DocumentOpenFailed { document_id, .. }
            | UiEvent::DocumentRefused { document_id, .. }
            | UiEvent::DocumentReopens { document_id }
            | UiEvent::Sending { document_id, .. }
            | UiEvent::SyncWarning { document_id, .. }
            | UiEvent::MemberRevoked { document_id, .. } => Some(*document_id),
            _ => None,
        }
    }
}

impl<S, P: ChannelPlane> UiEvent<S, P> {
    /// The document event of application `E` a `Viewport` carries, when the
    /// sum `S` holds one. An application's chrome reads its own events out of
    /// the relayed stream with it, and names no other application.
    pub fn viewport_event<E>(&self) -> Option<&E>
    where
        S: Embed<E>,
    {
        match self {
            Self::Viewport { event, .. } => event.peek(),
            _ => None,
        }
    }
}

/// The functions one retyping of a [`UiEvent`] applies to its channel
/// types, each from the plane `P` to the plane `Q`, or a refusal.
struct PlaneFns<C, S, D, M> {
    channel: C,
    space: S,
    direct: D,
    matches: M,
}

impl<E, P: ChannelPlane> UiEvent<E, P> {
    /// The same event with its document event passed through `app` and each
    /// channel type through its own function, or the first refusal. The one
    /// exhaustive list of variants every retyping below shares.
    fn retype<F, Q: ChannelPlane, X>(
        self,
        app: impl FnOnce(E) -> Result<F, X>,
        plane: PlaneFns<
            impl FnOnce(P::Event) -> Result<Q::Event, X>,
            impl FnOnce(P::SpaceEvent) -> Result<Q::SpaceEvent, X>,
            impl FnOnce(P::DirectEvent) -> Result<Q::DirectEvent, X>,
            impl FnMut(P::Matches) -> Result<Q::Matches, X>,
        >,
    ) -> Result<UiEvent<F, Q>, X> {
        let PlaneFns {
            channel,
            space,
            direct,
            matches,
        } = plane;
        Ok(match self {
            Self::Viewport { document_id, event } => UiEvent::Viewport {
                document_id,
                event: app(event)?,
            },
            Self::Presence { document_id, event } => UiEvent::Presence {
                document_id,
                event: app(event)?,
            },
            Self::Rest { id, evt } => UiEvent::Rest { id, evt },
            Self::Peers { document_id, peers } => UiEvent::Peers { document_id, peers },
            Self::Face { user_id, face } => UiEvent::Face { user_id, face },
            Self::ConnectionStatus {
                document_id,
                connected,
            } => UiEvent::ConnectionStatus {
                document_id,
                connected,
            },
            Self::RelayLink { connected } => UiEvent::RelayLink { connected },
            Self::Activity {
                document_id,
                counters,
            } => UiEvent::Activity {
                document_id,
                counters,
            },
            Self::DocumentReady { document_id, role } => {
                UiEvent::DocumentReady { document_id, role }
            }
            Self::DocumentRole { document_id, role } => UiEvent::DocumentRole { document_id, role },
            Self::DocumentRefused {
                document_id,
                refusal,
            } => UiEvent::DocumentRefused {
                document_id,
                refusal,
            },
            Self::DocumentReopens { document_id } => UiEvent::DocumentReopens { document_id },
            Self::Sending {
                document_id,
                sending,
                role,
            } => UiEvent::Sending {
                document_id,
                sending,
                role,
            },
            Self::SyncWarning { document_id, code } => UiEvent::SyncWarning { document_id, code },
            Self::DocumentTrash { document_id, state } => {
                UiEvent::DocumentTrash { document_id, state }
            }
            Self::MemberRevoked {
                document_id,
                revoked_user_id,
            } => UiEvent::MemberRevoked {
                document_id,
                revoked_user_id,
            },
            Self::DocumentShared {
                document_id,
                doc_type,
            } => UiEvent::DocumentShared {
                document_id,
                doc_type,
            },
            Self::Channel { channel_id, event } => UiEvent::Channel {
                channel_id,
                event: channel(event)?,
            },
            Self::ChannelActivity { channels } => UiEvent::ChannelActivity { channels },
            Self::EverythingRead => UiEvent::EverythingRead,
            Self::NewMessage {
                channel_id,
                mention,
                message,
            } => UiEvent::NewMessage {
                channel_id,
                mention,
                message,
            },
            Self::CallCue { channel_id, cue } => UiEvent::CallCue { channel_id, cue },
            Self::MemberChannels {
                channels,
                spaces,
                names,
                peers,
            } => UiEvent::MemberChannels {
                channels,
                spaces,
                names,
                peers,
            },
            Self::MessageSearch { query, channels } => UiEvent::MessageSearch {
                query,
                channels: channels
                    .into_iter()
                    .map(matches)
                    .collect::<Result<_, _>>()?,
            },
            Self::Space { space_id, event } => UiEvent::Space {
                space_id,
                event: space(event)?,
            },
            Self::DirectMessage { requested, event } => UiEvent::DirectMessage {
                requested,
                event: direct(event)?,
            },
            Self::DocumentOpenFailed { document_id, cause } => {
                UiEvent::DocumentOpenFailed { document_id, cause }
            }
            Self::AuthError { cause } => UiEvent::AuthError { cause },
            Self::ApiError {
                id,
                request,
                failure,
            } => UiEvent::ApiError {
                id,
                request,
                failure,
            },
            Self::FatalError { cause } => UiEvent::FatalError { cause },
            Self::KeyNotShared {
                document_id,
                members,
            } => UiEvent::KeyNotShared {
                document_id,
                members,
            },
            Self::SetupRequired => UiEvent::SetupRequired,
            Self::UpdateRequired => UiEvent::UpdateRequired,
            Self::SettingsChanged { settings } => UiEvent::SettingsChanged { settings },
            Self::Created {
                document_id,
                doc_type,
            } => UiEvent::Created {
                document_id,
                doc_type,
            },
            Self::CreateFailed { doc_type } => UiEvent::CreateFailed { doc_type },
            Self::Duplicated { id, outcome } => UiEvent::Duplicated { id, outcome },
            Self::Versions { document_id, event } => UiEvent::Versions { document_id, event },
        })
    }

    /// The same event, its document event passed through `f`.
    pub fn map<F>(self, f: impl FnOnce(E) -> F) -> UiEvent<F, P> {
        let plane = PlaneFns {
            channel: Ok,
            space: Ok,
            direct: Ok,
            matches: Ok,
        };
        match self.retype(|event| Ok::<_, Infallible>(f(event)), plane) {
            Ok(event) => event,
            Err(never) => match never {},
        }
    }

    /// The same event with its document event projected out of the sum `E`
    /// and its channel types out of the plane `P`. `None` when either holds
    /// another application's. The launcher hands a view its own events with
    /// it.
    pub fn project<F, Q: ChannelPlane>(self) -> Option<UiEvent<F, Q>>
    where
        E: Embed<F>,
        P: PlaneOf<Q>,
    {
        let plane = PlaneFns {
            channel: |event| P::project_event(event).ok_or(()),
            space: |event| P::project_space_event(event).ok_or(()),
            direct: |event| P::project_direct_event(event).ok_or(()),
            matches: |found| P::project_matches(found).ok_or(()),
        };
        self.retype(|event| event.project().map_err(drop), plane)
            .ok()
    }
}
