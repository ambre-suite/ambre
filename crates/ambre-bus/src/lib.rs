//! IPC message types for inter-thread communication in Ambre.
//!
//! Four thread envelopes, one per queue direction:
//! - `LogicCommand` (UI -> Logic) and `UiEvent` (Logic -> UI) -- see [`ui`].
//! - `SyncCommand` (Logic -> Sync) -- see [`command`].
//! - `LogicEvent` (Sync -> Logic) -- see [`event`].
//!
//! Plus the typed data planes carried inside the envelopes:
//! - **Content** -- the envelopes are generic over the document command and event
//!   they carry. Each application declares its own in its crate (`BUS-032`), and
//!   the Logic runtime sums them as `AppCommand` / `AppEvent`. [`content`] holds
//!   the seam, and [`port`] a view's two typed ends. The applications whose
//!   vocabulary has not moved yet keep it under [`app`], re-exported flat at the
//!   crate root. Document edits and viewport data, routed by `Id<Document>`.
//!   (See `ambre-spec-message-bus.md`.)
//! - **Service** (`RestCommand`/`RestEvent` + `Request` in [`rest`]) -- the
//!   correlatable request/response family carried by `...::Rest { id, ... }` on all
//!   four envelopes, defined once and forwarded verbatim.
//!
//! Transport split: `LogicCommand`/`UiEvent` travel UI <-> Logic over the [`conduit`] queues
//! in shared memory (typed Rust values, no serialization). The `SyncCommand`/`LogicEvent`
//! envelope crosses a `postMessage` boundary to the separate Sync worker. It, and the
//! `Rest*` payloads it carries, derives `Serialize`/`Deserialize` and is postcard-encoded
//! on that hop.

/// Tokens a thread mints in order, so a reply names its request.
pub mod token;

/// The activity summary an application adds to an update.
pub mod activity;
/// The value types several applications or the Sync worker share.
pub mod app;
/// The call envelopes between the UI thread and the Sync worker.
pub mod call;
/// The clipboard transport and its ownership token.
mod clipboard;
/// The `SyncCommand` envelope, Logic to Sync.
pub mod command;
/// The `Debug` of `SyncCommand`, written once, out of line.
mod command_debug;
/// The shared-memory queues of the Main instance.
pub mod conduit;
/// The seam that lets an application's own command and event cross the envelopes.
pub mod content;
/// The deletion of an account.
mod deletion;
/// The `LogicEvent` envelope, Sync to Logic.
pub mod event;
/// The interop vocabulary every application shares.
pub mod interop;
/// The `LogicCommand` envelope, UI to Logic.
pub mod logic;
/// The send discipline of the lossy class.
pub mod lossy;
/// What an application that shows pictures asks of the Sync worker.
pub mod media;
/// A view's one way to write to the Logic thread.
pub mod outbox;
/// The channel plane of the two UI to Logic envelopes.
pub mod plane;
/// A view's two typed ends of its queues to the Logic thread.
pub mod port;
/// The service plane: the correlatable request and response family.
pub mod rest;
/// The rows of the local store, as the service plane names them.
mod rest_rows;
/// The values of the service plane with rules of their own.
mod rest_values;
/// Whether the edits of a document leave for the relay.
mod sending;
/// The open sessions of an account, as the settings list them.
mod sessions;
/// The Logic thread's outbound handle to the Sync worker.
pub mod sink;
/// The Main side of a worker's start.
pub mod start;
/// The closed set of Sync warning codes.
pub mod sync_warning;
/// The `UiEvent` envelope, Logic to UI.
pub mod ui;
/// The version history of a document, between the page and the Logic thread.
mod versions;
/// The version a view's request carries and its answer echoes.
mod viewport_version;

// Re-export the main types for convenient use.
pub use activity::{
    Activity, ActivityAnchor, ActivityKind, ActivitySummary, CallCue, CueKind, MentionScope,
};
// The channel types of the service plane, which the Sync worker reads.
pub use app::murmure::{
    AnswerOutcome, Authored, ChannelActivity, ChannelDocument, ChannelMeta, ChannelName,
    ChannelPlace, ChannelTopic, Consent, ContentHash, DirectAnswer, DirectMember, DirectPeers,
    DirectRequest, DocumentActivity, Emoji, InitialsRefused, LinkReceipt, MediaType, MemberChannel,
    Mentions, Messages, Octets, SealedChannelKey, SpaceColour, SpaceInitials, SpaceMark,
    TOPIC_MAX_CHARS, Unread,
};
// The grid coordinates Trame and Prose share.
/// The side of the square an avatar picture is encoded at (`PROFILE-012`).
pub use ambre_protocol::AVATAR_EDGE;
/// The head of a membership log, which a [`KeptLog`] holds.
pub use ambre_protocol::LogHead;
pub use app::grid::{CellPos, CellRect, Col, MergeSpan, Row};
pub use call::{CallMembers, CallSignal, PageDescription};
pub use clipboard::{
    ClipToken, ClipboardBlob, CopyOutcome, CopyRequest, CopyTicket, CopyTurn, KeptCopy,
    PasteIntake, PasteSource, PictureStep, PictureTarget,
};
pub use command::{CataloguedName, SyncCommand};
pub use content::{Embed, Mutation, Traffic};
pub use deletion::{DeletionAsk, DeletionPlan, DeletionStep, Departures, Holding};
pub use event::{
    ApiRequest, AuthFailure, ChannelRemoval, FoldAnswer, KeptLog, KeptLogRow, LeaseAnswer,
    LogicEvent, OpenFailure, PassphraseVerdict, ProofReach, SignedDelta, SnapshotPurpose,
    SnapshotVerdict, Successor,
};
pub use logic::{CopyRead, LogicCommand, StoreOutcome, StoreRoom};
pub use lossy::{LossyOutcome, is_lossy_class};
pub use media::MediaRequest;
pub use outbox::{Lane, Outbox, SendOutcome, WriteRight};
pub use plane::{ChannelPlane, NoChannels, PlaneOf};
pub use port::{Feed, Port};
pub use rest::{
    AvatarFace, Confidential, DocumentRow, DocumentSummary, DraftKey, FetchedAvatar,
    InstanceLimits, KeySetup, MemberInfo, MemberStanding, Plaintext, PushOutcome, RecipientKeys,
    RecordRow, RecoveryWords, Request, RestCommand, RestEvent, RowLabel, RowPlace, SealedRow,
    StorageUse, TrashAct, TrashState, TrashStay, next_request,
};
pub use sending::Sending;
pub use sessions::{Browser, DeviceName, OpenSession, SessionAsk, SessionPlace, System};
pub use sink::CommandSink;
pub use token::{Token, TokenKind};
pub use ui::{DuplicateFailure, FatalCause, MentionState, UiEvent};
pub use versions::{VersionAnswer, VersionFailure, VersionList, VersionRequest};
pub use viewport_version::ViewportVersion;

// Re-export core types so that users don't need to depend on ambre-core directly.
/// The text offsets, one family per unit, for a crate that reaches the core
/// through this one (`ambre-canvas`).
pub use ambre_core::text_offset::{
    Byte, Char, Utf16, byte_span_to_chars, byte_to_char, char_len, char_span_to_bytes, char_to_byte,
};
pub use ambre_core::{
    ApiFailure, ChannelDocumentKind, DocType, Email, FixedBytes, FracMs, HttpStatus, Instant, Ms,
    PageLoad, PublicKey, Rank, RefusalCode, Relay, Role, Seq, TimeSpan, UnreadableCause, Uuid,
};

/// The tests of the clipboard transport.
#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod clipboard_tests;
