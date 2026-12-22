//! Relayed service plane -- the correlatable request/response family.
//!
//! Most P3 traffic is a pure relay. The UI asks for an operation, and the Logic
//! thread forwards it verbatim to the Sync thread, which performs the REST,
//! crypto and WebSocket work. The response travels back the same way. Modelling
//! each step as its own enum variant produced four near-identical enums linked
//! by ~300 lines of hand-written 1:1 mapping (the "P3 triplication").
//!
//! Instead, this family is defined **once** here and carried by thin envelopes:
//!
//! ```text
//! LogicCommand::Rest { id, cmd: RestCommand }   // UI    -> Logic
//! SyncCommand ::Rest { id, cmd: RestCommand }   // Logic -> Sync
//! LogicEvent  ::Rest { id, evt: RestEvent }     // Sync  -> Logic
//! UiEvent     ::Rest { id, evt: RestEvent }     // Logic -> UI
//! ```
//!
//! The Logic dispatcher collapses to a single forwarding arm, plus a tiny hook
//! for the few service ops that also mutate Logic state. `Logout` is one: it
//! clears the document registry. Adding a service op = one `RestCommand` variant +
//! one `RestEvent` variant, edited in one place.
//!
//! # What is *not* here
//! - **Content plane** (`AppCommand` / `AppEvent`, `MurmureCommand` /
//!   `MurmureEvent`): document edits and viewport data, routed by `Id<Document>`.
//!   Channel commands are routed by `Id<Channel>` inside the Logic thread. See
//!   [`crate::logic`].
//! - **Control** (`OpenDocument`, `CloseDocument`, `OpenChannel`,
//!   `CloseChannel`): fire-and-forget, no single response to correlate -- kept
//!   as explicit envelope variants.
//! - **Server push** (`Remote*`, `ConnectionStatus`, `SyncWarning`,
//!   `MemberRevoked`, `*ParticipantJoined/Left`): unsolicited, no originating
//!   request -- kept explicit.
//! - **Errors** (`AuthError`, `ApiError`): may be either a response or a
//!   spontaneous server error; kept explicit for now (correlating errors by
//!   request is a later refinement).

use serde::{Deserialize, Serialize};

use crate::{Authored, DocType, Instant, Role};
use ambre_core::id::{Avatar, Channel, Document, Id, Meeting, User};

// -----------------------------------------------------------------------------
// Secret-carrying IPC fields (H5)
// -----------------------------------------------------------------------------

/// Secret bytes and secret text that cross the UI -> Logic -> Sync boundary.
/// `Confidential<Plaintext>` carries a plaintext on its way to or from a
/// seal. `Confidential<RecoveryWords>` carries the recovery words. The generic lives in `ambre-core` on
/// [`ambre_core::Secret`], so a crate that cannot depend on the bus holds
/// them too. A passphrase travels as `Confidential<Passphrase>`.
pub use ambre_core::{Confidential, Plaintext, RecoveryWords};

// -----------------------------------------------------------------------------
// The public keys of a recipient
// -----------------------------------------------------------------------------

/// The two public keys the relay serves for a recipient. The exchange key
/// receives a wrapped copy, and an invite binds the signing key to them.
///
/// The fingerprint covers both, so the pin of a confirmed recipient holds
/// both too. A pin of the exchange key alone would take a signing key the
/// relay swapped in as trusted (`CHROME-141`, audit `P44`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipientKeys {
    pub exchange: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
    pub signing: ambre_core::FixedBytes<ambre_core::PublicKey>,
}

// -----------------------------------------------------------------------------
// Request -- request/response correlation
// -----------------------------------------------------------------------------

/// The family of service requests: a `Seq<Request>` ties a
/// [`RestCommand`] to the [`RestEvent`] that answers it.
///
/// Issued in the Main instance by [`next_request`] and echoed unchanged by
/// the Sync worker. Lets a UI with several P3 operations in flight
/// route each response to its call-site, and apply per-request timeout / retry. The
/// previous fire-and-forget, stringly-correlated model could do neither.
///
/// An answer that no request asked for, such as the Sync worker's silent
/// re-login, carries no request at all: its id is `None`.
pub enum Request {}

impl ambre_core::SeqKind for Request {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RequestId");
}

impl ambre_core::seq::Wire for Request {}

/// The one issuer of the Main instance, shared by the UI and Logic threads
/// over its heap. The Sync worker has its own memory and so its own static,
/// and it never issues (`BUS-004`).
static REQUESTS: ambre_core::SharedIssuer<Request> = ambre_core::SharedIssuer::new(());

/// A request id unique to the Main instance.
#[must_use = "a request id issued and dropped wastes a number"]
pub fn next_request() -> ambre_core::Seq<Request> {
    REQUESTS.issue()
}

// -----------------------------------------------------------------------------
// Business-shared response types (zero crypto -- names already decrypted by Sync)
// -----------------------------------------------------------------------------

/// Summary of a document (for lists and navigation).
///
/// The `name` is decrypted by the Sync thread -- the Logic and UI threads see it
/// in plaintext.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentSummary {
    pub document_id: Id<Document>,
    pub doc_type: DocType,
    /// Decrypted from `name_enc` by the Sync thread.
    pub name: Option<ambre_core::Validated<ambre_core::Name>>,
    pub role: Role,
    /// The owner of the document, as the relay lists it (routing metadata,
    /// plaintext). `None` when no relay listed it, or a relay that predates
    /// the field answered.
    pub owner: Option<Id<User>>,
    /// The relay's clock when it last wrote the document. `None` when no
    /// relay listed it: a document known to this session alone.
    pub updated_at: Option<Instant<ambre_core::Relayed>>,
    /// Total member count (routing metadata, plaintext). `> 1` => shared.
    pub member_count: ambre_core::Count<ambre_core::Members>,
    /// When the relay deletes the document under the retention of the
    /// instance, on the clock of `updated_at`. `None` with no retention, and
    /// for a kind that never expires (`SRV-379`).
    pub expires_at: Option<Instant<ambre_core::Relayed>>,
}

/// The limits of the instance, as the relay answers them (`SRV-377`). Both
/// `None` on an instance with no limit, or a relay that predates the answer
/// (`SRV-378`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstanceLimits {
    /// The cap of each account and the bytes it counts for the user.
    pub cap: Option<StorageUse>,
    /// How long the instance keeps a Prose, Trame or Toile document after
    /// its creation.
    pub retention: Option<ambre_core::TimeSpan<ambre_core::Sec>>,
}

/// The cap of each account, and the bytes it counts for the user
/// (`SRV-383`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageUse {
    /// The bytes each account may store.
    pub cap: ambre_core::Count<ambre_core::Octets>,
    /// The bytes the cap counts for the user.
    pub stored: ambre_core::Count<ambre_core::Octets>,
}

impl StorageUse {
    /// The bytes the user may still add, zero once the cap is reached.
    #[must_use]
    pub fn left(self) -> ambre_core::Count<ambre_core::Octets> {
        self.cap.minus(self.stored)
    }

    /// Whether the user holds the cap or more: each write that adds bytes
    /// is refused (`SRV-384`).
    #[must_use]
    pub fn is_full(self) -> bool {
        self.stored >= self.cap
    }
}

/// An avatar picture as the relay served it, with the id that names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchedAvatar {
    pub avatar: Id<Avatar>,
    pub bytes: ambre_core::Payload<ambre_core::AvatarJpeg>,
}

/// The picture of an avatar decoded for a canvas: a square of RGBA samples
/// masked to a circle (`ambre-spec-profile.md section 3`). The Logic thread
/// decodes it, so the view paints it with no decode of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvatarFace {
    /// The picture the samples come from.
    pub avatar: Id<Avatar>,
    /// The side of the square, in samples.
    pub size: ambre_core::Size<ambre_core::Px<ambre_core::Image>>,
    /// Non-premultiplied RGBA8, row-major, transparent outside the circle.
    pub pixels: ambre_core::Payload<ambre_core::RgbaPixels>,
}

/// Member of a document or channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberInfo {
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub email: ambre_core::Email,
    pub role: Role,
    /// What the signed membership log says of this row
    /// (`ambre-spec-membership.md`, `SYNC-103`).
    pub standing: MemberStanding,
    /// Whether the member still has to answer the request of a direct
    /// message (`SRV-445`).
    pub consent: crate::Consent,
    /// The id of the member's avatar picture, `None` for the initials
    /// (`ambre-spec-profile.md section 3`).
    pub avatar: Option<Id<Avatar>>,
}

/// What the signed membership log says of one member row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberStanding {
    /// A chain of valid entries links the row to the first entry of the log.
    Verified,
    /// No valid chain reaches the row: it stands on the relay's word alone
    /// (`SYNC-108`).
    Unverified,
    /// The log's latest valid entry for the member removes them, whatever the
    /// relay serves (`SYNC-109`).
    Revoked,
}

/// The key of a draft row in the local store, or a bound of a range of
/// such keys. The Murmure shelf spells it; the store and the seal only carry
/// it. It orders as its text, which is the order the store ranges keys in.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DraftKey(String);

/// The key spells a channel and a thread a peer named, so its Debug form is
/// its length alone (audit `W460`).
impl std::fmt::Debug for DraftKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DraftKey({} bytes)", self.0.len())
    }
}

impl DraftKey {
    /// The key spelled as `text`.
    pub fn new(text: String) -> Self {
        Self(text)
    }

    /// The key of the store row a tag names: its hex digits. A draft row is
    /// keyed by the tag of the composer's key (`RESID-036`).
    pub fn of_tag(tag: &ambre_core::FixedBytes<ambre_core::RowTag>) -> Self {
        Self(tag.to_hex())
    }

    /// The two bounds that hold every key of the store.
    pub fn every() -> (Self, Self) {
        (Self(String::new()), Self("\u{10FFFF}".to_owned()))
    }

    /// The key's text, for the store call and the seal's associated data.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for DraftKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a row sits in the local store. Its seal is bound to it, so a row
/// moved to another place stops opening (`ambre-spec-residency.md` section 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RowPlace {
    /// A snapshot or a delta of this document. The seal binds which one, so
    /// a snapshot row served as a delta stops opening (`RESID-033`).
    Document(Id<Document>, DocumentRow),
    /// The draft the store keeps under this key: the tag of the draft's
    /// own key, so the row key names no channel (`RESID-036`).
    Draft(DraftKey),
    /// A record of the store under its row key: the tag of the document,
    /// the contact or the user it belongs to. The plaintext names that
    /// identifier, so no row key has to (`RESID-036`).
    Record(RecordRow, ambre_core::FixedBytes<ambre_core::RowTag>),
}

/// Which record of the local store a sealed row is. The seal binds the
/// kind, so a pin served as an inviter does not open (`RESID-038`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RecordRow {
    /// What the store's ledger knows of one document (`RESID-008`).
    Ledger,
    /// The inviter an open of one document proved (`SYNC-238`).
    Inviter,
    /// Where the log of one document stood (`SYNC-290`).
    KeptLog,
    /// The keys pinned for one contact (`ambre-spec-key-verification.md`).
    Pin,
    /// The settings document of the user (`SETTINGS-031`).
    Settings,
    /// One earlier session of this user on one document: its PeerID and
    /// its nonce (`AUTHOR-028`, `RESID-044`).
    Session,
}

/// What a tag of the local store names (`RESID-035`). The store keys each
/// row by these tags, so a row key names no user, document or contact.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RowLabel {
    /// The database of the user of the session.
    User,
    /// The rows of this document.
    Document(Id<Document>),
    /// The pin of this contact.
    Contact(Id<User>),
    /// The draft the composer keeps under this key, which names a channel
    /// and a thread.
    Draft(DraftKey),
    /// One session of this user on this document, under this PeerID. A
    /// PeerID is a lasting pseudonym, so no row key holds it (`RESID-044`).
    Session(Id<Document>, ambre_core::PeerId),
}

/// Which row of a document's copy a sealed row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentRow {
    /// The snapshot of the copy.
    Snapshot,
    /// One delta past the snapshot.
    Delta,
}

/// One row of the local store, as the store holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SealedRow {
    pub place: RowPlace,
    pub sealed: ambre_core::Payload<ambre_core::SealedRowBytes>,
}

/// User (search result).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserInfo {
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub email: ambre_core::Email,
}

// -----------------------------------------------------------------------------
// RestCommand -- relayed service request (UI -> Logic -> Sync)
// -----------------------------------------------------------------------------

/// A correlatable service request. Carried inside `LogicCommand::Rest` and
/// forwarded verbatim as `SyncCommand::Rest`; the Sync thread answers with the
/// matching [`RestEvent`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RestCommand {
    // -- Session -----------------------------------------------------------------
    /// Open the stored keys of the signed-in account. -> `SessionReady`. An
    /// account that owes its keys answers `LogicEvent::SetupRequired`: the
    /// unlock creates no key, and `SetUpKeys` alone creates them.
    Unlock {
        /// The account passphrase. Wiped on drop by [`ambre_core::Confidential`]
        /// once the Sync thread finishes deriving the user key.
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
    /// Set up the keys of the account this session signed in with the
    /// provider, sealed under `passphrase` (`CHROME-098`). The relay already
    /// knows who the person is, so no identity travels. No command creates an
    /// account no provider vouched for (`SRV-319`).
    /// -> `AccountCreated { recovery_words }`, then `SessionReady`.
    SetUpKeys {
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
    /// Dev-only: authenticate as `username` (created on the fly server-side),
    /// deriving keys deterministically from the username. Triggered by the
    /// `?user=<name>` URL param to test multi-user behaviour on one machine.
    /// Rejected unless the server runs with `DEV_MODE`. -> `SessionReady`.
    DevLogin {
        username: ambre_core::Validated<ambre_core::DisplayName>,
    },
    /// Change the account passphrase. -> `PassphraseChanged`.
    ChangePassphrase {
        current_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
        new_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
    /// Account recovery via 24-word BIP39 phrase. -> `AccountRecovered`.
    RecoverAccount {
        recovery_words: Confidential<RecoveryWords>,
        new_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
    /// Draw a passphrase to offer on a form that sets a new one (`ZK-062`).
    /// The worker draws six BIP39 English words the floor admits, with no
    /// session. -> `PassphraseOffered`.
    OfferPassphrase,
    /// Log out. The Logic thread clears its document registry on dispatch (hook),
    /// then the Sync thread zeroizes all keys. -> `LoggedOut`.
    Logout,

    // -- Document CRUD -----------------------------------------------------------
    /// List accessible documents. -> `DocumentList`.
    ListDocuments,
    /// Create a document. -> `DocumentCreated`.
    CreateDocument {
        doc_type: DocType,
        /// Plaintext name (encrypted by the Sync thread before upload).
        name: ambre_core::Validated<ambre_core::Name>,
    },
    /// Delete a document. The Logic thread drops its in-memory state (hook). -> `DocumentDeleted`.
    DeleteDocument { document_id: Id<Document> },
    /// Rename a document. -> `DocumentRenamed`.
    RenameDocument {
        document_id: Id<Document>,
        name: ambre_core::Validated<ambre_core::Name>,
    },

    // -- Sharing -----------------------------------------------------------------
    /// Phase 1 of the TOFU two-phase invite (`ambre-spec-key-verification.md`):
    /// resolve the invitee and fetch their public key **without wrapping**, so
    /// the user can verify the fingerprint before any Document Key is shared.
    /// -> `InviteeKey`.
    FetchInviteeKey {
        document_id: Id<Document>,
        invitee_email: ambre_core::Email,
    },
    /// Fetch the exchange key of a user the client already names, such as a
    /// member of a space, **without wrapping**. The user compares it with the
    /// pin before a direct message wraps a key for them. -> `MemberKey`.
    FetchMemberKey { user_id: Id<User> },
    /// Phase 2 of the invite. `expect_exchange_pub_key` is the key the user confirmed
    /// (pinned) in phase 1. Sync re-fetches the invitee's key and wraps the Document Key
    /// **only if it still matches**. That closes the TOCTOU hole a compromised server holds
    /// between the two phases. On mismatch the invite fails with an explicit error. ->
    /// `InviteSent`.
    ///
    /// `invitee` is the user phase 1 answered, whom Sync finds again or
    /// refuses the invite. `now` is the instant the user confirmed, since
    /// Logic has no clock. A direct message of two stamps its notice of
    /// the third member with it (the Murmure channels spec).
    ///
    /// `invitee_email` is `None` for a member known by id alone, such as a
    /// member of a space: Sync then fetches the keys of `invitee` itself.
    InviteToDocument {
        document_id: Id<Document>,
        invitee_email: Option<ambre_core::Email>,
        invitee: Id<User>,
        role: Role,
        expect_exchange_pub_key: ambre_core::FixedBytes<ambre_core::ExchangePublicKey>,
        now: Instant<Authored>,
    },
    /// Revoke a member (triggers the full key-rotation sequence). -> `RevocationComplete`.
    RevokeFromDocument {
        document_id: Id<Document>,
        user_id: Id<User>,
    },
    /// Leave a document: this user's own removal, and nothing else. The members
    /// who stay pay the rotation it leaves owed (`SYNC-127`). -> `DocumentLeft`.
    LeaveDocument { document_id: Id<Document> },
    /// List current members. -> `DocumentMembers`.
    ListDocumentMembers { document_id: Id<Document> },
    /// Update a member's role. -> `MemberRoleUpdated`.
    UpdateDocumentMemberRole {
        document_id: Id<Document>,
        user_id: Id<User>,
        role: Role,
    },

    // -- Users -------------------------------------------------------------------
    /// Search users by email prefix. -> `UserSearchResults`.
    SearchUsers {
        query: ambre_core::Validated<ambre_core::UserSearch>,
    },

    // -- Avatar ------------------------------------------------------------------
    /// Make the picture of `file` the avatar of this user. -> `AvatarSet`.
    /// The Sync worker crops, scales and encodes it first (`PROFILE-012`).
    /// The picture is never sealed: the relay holds it in the clear
    /// (`ZK-018`).
    SetAvatar {
        file: ambre_core::Payload<ambre_core::PictureFile>,
    },
    /// Show the initials of this user again. -> `AvatarSet` with no id.
    RemoveAvatar,
    /// Fetch the avatar picture of `user_id`. -> `AvatarFetched`.
    FetchAvatar { user_id: Id<User> },

    // -- Media -------------------------------------------------------------------
    /// Upload a media file. -> `MediaUploaded`.
    ///
    /// It names no media type: the application keeps its own, and the relay
    /// learns nothing of the blob beyond its size (`SYNC-053`).
    UploadMedia {
        document_id: Id<Document>,
        /// Raw (unencrypted) media bytes.
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
    /// Download a media file. -> `MediaDownloaded`.
    DownloadMedia {
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },
    /// Erase this user's upload of a media file. -> `MediaErased`.
    ///
    /// The relay removes the object once its last uploader asks
    /// (`SRV-139`). A refusal leaves nothing of this user's to erase, so it
    /// answers `MediaErased` too; only a failure to reach the relay is an error.
    EraseMedia {
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },

    // -- The native file (`.ambre`) ----------------------------------------------
    //
    // Neither of these reaches the relay, and they are the only service requests that do
    // not. They are here because the *hops* are what they need. Sealing is cryptography, so
    // it runs in the Sync worker and nowhere else (`ARCH-004`). This plane is how the
    // interface asks that worker for something and gets a correlated answer back. Nothing
    // about them touches a session: a signed-out user, or an offline one, still seals and
    // opens their own files (`ambre-spec-docfile.md section 5`).
    //
    /// Seal a plaintext `.ambre` under `passphrase`. -> `DocFileSealed`
    /// / `DocFileSealFailed` / `DocFileSealRefused`.
    SealDocFile {
        /// A whole plaintext container, header included.
        plaintext: Confidential<Plaintext>,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },
    /// Open a sealed `.ambre` with `passphrase`. -> `DocFileOpened`
    /// / `DocFileOpenFailed`.
    OpenDocFile {
        /// A whole sealed container, header included.
        sealed: ambre_core::Payload<ambre_core::SealedContainer>,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    },

    // -- The local store (`ambre-spec-residency.md` section 3) -------------------
    //
    // Served inside the Sync worker too, under a key the session's seed derives
    // there and nowhere else (`RESID-026`). Without a session there is no key,
    // and both answer `LocalStoreLocked`.
    //
    /// Seal one row of the local store. -> `LocalRowSealed` / `LocalStoreLocked`.
    SealLocalRow {
        place: RowPlace,
        plaintext: Confidential<Plaintext>,
    },
    /// Open rows the local store holds. -> `LocalRowsOpened` /
    /// `LocalStoreLocked`.
    OpenLocalRows { rows: Vec<SealedRow> },
    /// Tag what each label names, for the row keys of the store. ->
    /// `LocalRowsTagged` / `LocalStoreLocked`.
    TagLocalRows { labels: Vec<RowLabel> },

    // -- Meetings (Rendez-Vous) --------------------------------------------------
    /// Create an ephemeral meeting room. -> `MeetingCreated`.
    CreateMeeting {
        name: ambre_core::Validated<ambre_core::Name>,
    },
    /// Join a meeting. -> `MeetingJoined`.
    JoinMeeting { meeting_id: Id<Meeting> },
    /// Leave a meeting. -> `MeetingLeft`.
    LeaveMeeting { meeting_id: Id<Meeting> },
    /// End a meeting for all participants. -> `MeetingEnded`.
    EndMeeting { meeting_id: Id<Meeting> },

    // -- Provider sign-in ----------------------------------------------------------
    /// Ask the relay for the address of `provider`'s authorization page.
    /// -> `ProviderAddress`.
    ProviderSignIn { provider: ambre_core::OidcProvider },
    /// Exchange the `code` and `state` a provider returned with. -> `ProviderSignedIn`.
    /// The session tokens stay on the Sync worker; the socket stays closed until
    /// the keys are unlocked or set up.
    ProviderReturn {
        provider: ambre_core::OidcProvider,
        code: ambre_core::Credential<ambre_core::OidcCode>,
        state: ambre_core::Credential<ambre_core::OidcState>,
    },
    /// Open the session this device kept from an earlier page, if any
    /// (`SRV-323`). The page sends it at boot, when no provider return and no
    /// development name signs it in. -> `SessionReady`, or `NoKeptSession`.
    ResumeSession,

    // -- Direct message requests (the Murmure channels spec) --------------------
    /// List the direct messages that wait for this user's answer. ->
    /// `DirectRequests`. A failure is logged and answers nothing.
    ListDirectRequests,
    /// Answer the request of a direct message. -> `DirectRequestAnswered`,
    /// whatever the relay answers.
    AnswerDirectRequest {
        channel_id: Id<Channel>,
        answer: crate::DirectAnswer,
    },
}

// -----------------------------------------------------------------------------
// RestEvent -- relayed service response (Sync -> Logic -> UI)
// -----------------------------------------------------------------------------

ambre_core::define_flag! {
    /// Whether the account holds its sealed keys on the relay (`CHROME-096`):
    /// what follows a provider sign-in is an unlock or a setup.
    pub enum KeySetup {
        /// No key is stored yet: the next step sets the keys up.
        Absent,
        /// The keys are stored: the next step unlocks them.
        Stored,
    }
}

/// A correlatable service response. Carried inside `LogicEvent::Rest` and
/// forwarded verbatim as `UiEvent::Rest`, echoing the originating
/// [`Request`], or `None` for an answer no request asked for.
///
/// Success responses only: failures arrive as the explicit `AuthError` /
/// `ApiError` envelope variants (which may also be spontaneous).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RestEvent {
    // -- Session -----------------------------------------------------------------
    SessionReady {
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
    },
    /// Display `recovery_words` **exactly once**; they cannot be retrieved later.
    AccountCreated {
        recovery_words: Confidential<RecoveryWords>,
    },
    PassphraseChanged,
    AccountRecovered,
    /// The passphrase the Sync worker drew for the form that asked
    /// (`ZK-062`, `CHROME-594`). The form writes it into its fields and keeps
    /// it nowhere else. One field and no name, so the reader of the UI
    /// thread stays small.
    PassphraseOffered(ambre_core::Confidential<ambre_core::Passphrase>),
    LoggedOut,

    // -- Document CRUD -----------------------------------------------------------
    DocumentList {
        documents: Vec<DocumentSummary>,
        /// The limits of the instance, read beside the list (`SRV-377`).
        limits: InstanceLimits,
    },
    /// A document was created. The Logic thread records its `doc_type` (hook)
    /// until the first snapshot so it can build the matching state.
    DocumentCreated {
        document_id: Id<Document>,
        doc_type: DocType,
    },
    DocumentDeleted {
        document_id: Id<Document>,
    },
    DocumentRenamed {
        document_id: Id<Document>,
    },

    // -- Sharing -----------------------------------------------------------------
    /// Phase 1 answer of the TOFU invite (`ambre-spec-key-verification.md`).
    /// Carries the invitee's two public keys (for the byte comparison against
    /// the `trusted_keys` store, done on the Main thread) and the
    /// already-formatted `fingerprint` string (the chrome never hashes).
    InviteeKey {
        document_id: Id<Document>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        /// Whether a provider proved `email`. An asserted one may be a squat,
        /// so the prompt says so before any key is wrapped (`CHROME-138`).
        email_proof: ambre_core::EmailProof,
        /// The two keys the relay serves, both compared with the pin.
        keys: RecipientKeys,
        fingerprint: ambre_core::Opaque<ambre_core::KeyFingerprints>,
    },
    /// The answer to `FetchMemberKey`: the keys the relay serves for that
    /// user, and their fingerprint, for the same comparison with the pin.
    MemberKey {
        user_id: Id<User>,
        keys: RecipientKeys,
        fingerprint: ambre_core::Opaque<ambre_core::KeyFingerprints>,
    },
    InviteSent {
        document_id: Id<Document>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        /// The pin of the inviter's own signing key. The invite link carries
        /// it, so the invitee's first open checks the log against it
        /// (`SYNC-205`, `SYNC-208`).
        inviter: ambre_core::FixedBytes<ambre_core::InviterPin>,
    },
    /// Revocation initiated by **this** client is complete.
    RevocationComplete {
        document_id: Id<Document>,
    },
    /// This user left the document; the Sync worker closed it.
    DocumentLeft {
        document_id: Id<Document>,
    },
    DocumentMembers {
        document_id: Id<Document>,
        members: Vec<MemberInfo>,
    },
    MemberRoleUpdated {
        document_id: Id<Document>,
        user_id: Id<User>,
        role: Role,
    },

    // -- Users -------------------------------------------------------------------
    UserSearchResults {
        users: Vec<UserInfo>,
    },

    // -- Avatar ------------------------------------------------------------------
    /// The avatar of this user changed: the id of its picture, or `None` for
    /// the initials.
    AvatarSet {
        avatar: Option<Id<Avatar>>,
    },
    /// The avatar picture of `user_id`. `None` when the relay serves none:
    /// the user set no picture, or shares no document with this one
    /// (`PROFILE-009`).
    AvatarFetched {
        user_id: Id<User>,
        picture: Option<FetchedAvatar>,
    },

    // -- Media -------------------------------------------------------------------
    MediaUploaded {
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },
    MediaDownloaded {
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
        /// Decrypted raw media bytes, ready for display.
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
    MediaErased {
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },

    // -- The native file (`.ambre`) ----------------------------------------------
    /// The sealed file, ready for the user's disk.
    DocFileSealed {
        data: ambre_core::Payload<ambre_core::SealedContainer>,
    },
    /// Sealing did not happen, so there is no file. Carries no detail. Two
    /// failures reach here: a key derivation out of memory, and a document past
    /// the AEAD size limit. The user acts on neither differently.
    DocFileSealFailed,
    /// The passphrase falls under the strength floor, for the reason it names,
    /// so nothing was derived or sealed (`DOCFILE-022`). The prompt shows the
    /// reason and asks again.
    DocFileSealRefused {
        weakness: ambre_core::PassphraseWeakness,
    },
    /// The plaintext container the sealed file held. The caller reads its
    /// header as it would a file off the disk: the seal changes nothing about
    /// dispatch, version recovery or the schema gate.
    DocFileOpened {
        plaintext: Confidential<Plaintext>,
    },
    /// The file did not open. **Deliberately one variant for two causes:** the
    /// tag cannot tell a wrong passphrase from a modified file, so naming one
    /// would be a guess. The surface says both (`DOCFILE-016`).
    DocFileOpenFailed,

    // -- The local store ---------------------------------------------------------
    /// The row, sealed for the store.
    LocalRowSealed {
        sealed: ambre_core::Payload<ambre_core::SealedRowBytes>,
    },
    /// The rows asked for, in their order. `None` is a row this session cannot
    /// open. It was sealed under another key or at another place, modified, or
    /// held in the clear before the store was sealed (`RESID-027`).
    LocalRowsOpened {
        rows: Vec<Option<Confidential<Plaintext>>>,
    },
    /// The tag of each label asked, in their order (`RESID-035`).
    LocalRowsTagged {
        tags: Vec<ambre_core::FixedBytes<ambre_core::RowTag>>,
    },
    /// No session holds a key yet, so nothing was sealed or opened.
    LocalStoreLocked,

    // -- Meetings (Rendez-Vous) --------------------------------------------------
    MeetingCreated {
        meeting_id: Id<Meeting>,
    },
    MeetingJoined {
        meeting_id: Id<Meeting>,
    },
    MeetingLeft {
        meeting_id: Id<Meeting>,
    },
    MeetingEnded {
        meeting_id: Id<Meeting>,
    },

    // -- Provider sign-in ----------------------------------------------------------
    /// The provider's authorization address, and the `state` the relay bound to it.
    ProviderAddress {
        url: ambre_core::Opaque<ambre_core::ProviderUrls>,
        state: ambre_core::Credential<ambre_core::OidcState>,
    },
    /// The provider return was exchanged. The tokens stayed on the Sync worker;
    /// `keys_stored` says whether the next step is an unlock or a setup.
    ProviderSignedIn {
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        keys_stored: KeySetup,
    },

    // -- Account -------------------------------------------------------------------
    /// A provider-verified account reclaimed the address of this session's
    /// account (`SRV-029`, `SRV-321`). Follows the `SessionReady` it belongs
    /// to; the launcher names the reclaim (`CHROME-146`). Appended last, so
    /// the tags of the variants above do not move.
    AddressReclaimed,
    /// The device keeps no session, or keeps a record that does not open,
    /// which is then erased (`SRV-323`). The page stays on the sign-in
    /// screen.
    NoKeptSession,
    /// The document that holds the settings of the account, found or claimed
    /// once the session is ready (`SETTINGS-007`). The Logic thread opens it.
    SettingsDocumentFound {
        document_id: Id<Document>,
    },
    /// The relay refused the session the device kept, for good, and the
    /// record was erased (`SRV-326`). The sign-in panel says that the session
    /// on this device ended (`CHROME-561`).
    KeptSessionEnded,
    /// The relay could not renew the kept session past the last retry, and
    /// the record stays (`SRV-331`). The page says that it cannot reach the
    /// relay, and asks again later (`CHROME-562`).
    KeptSessionUnreachable,

    // -- Direct message requests -------------------------------------------------
    /// The direct messages that wait for this user's answer, oldest first.
    DirectRequests {
        requests: Vec<crate::DirectRequest>,
    },
    /// The relay's verdict on an answer to the request of `channel_id`.
    DirectRequestAnswered {
        channel_id: Id<Channel>,
        answer: crate::DirectAnswer,
        outcome: crate::AnswerOutcome,
    },
}
