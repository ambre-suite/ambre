//! The internal event bus. It carries WebSocket frames and the results of
//! spawned tasks into the non-blocking select loop. JS callbacks
//! (onmessage, onclose, onerror) and HTTP tasks spawned via `spawn_local`
//! send them.

use super::*;

ambre_core::define_flag! {
    /// The outcome of a silent token refresh after a socket auth rejection.
    pub(super) enum Reauth {
        /// The refresh failed: a fallback sign-in is needed.
        Failed,
        /// The access token was renewed: the socket can reopen.
        Renewed,
    }
}

#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(
        dead_code,
        reason = "only the wasm socket and request callbacks raise these events"
    )
)]
pub(super) enum SyncEvent {
    WsMessage(WsServerMsg),
    /// The socket closed with `code`, or failed with no close frame, which
    /// carries no code (`SYNC-070`).
    WsDisconnected {
        code: Option<Bounded<CloseCode>>,
        reason: String,
    },
    WsError,
    /// A frame arrived under a newer wire version than this build's
    /// (`ambre-spec-sync.md`, `SYNC-137`).
    WireOutdated,
    /// Fired by a backoff timer scheduled after a disconnect: time to attempt a
    /// fresh WebSocket connection (see [`schedule_reconnect`](SyncState::schedule_reconnect)).
    ReconnectNow,
    /// Fired by the timer armed when the relay stopped a replay: ask again
    /// from the document's cursor (`SYNC-153`). A later stop or a reconnect
    /// makes the timer stale.
    ReplayRetry {
        document_id: Id<Document>,
        ticket: ambre_core::Seq<generation::ReplayTicket>,
    },
    /// Fired by the timer armed when the relay failed to sequence a delta:
    /// send it again with every later one (`SYNC-159`). A later failure or
    /// refusal makes the timer stale.
    ResendRetry {
        document_id: Id<Document>,
        ticket: ambre_core::Seq<generation::ResendTicket>,
    },
    /// Fired a period after a batch of the edits that waited their turn: send
    /// the next one (`SYNC-424`).
    QueueDue {
        document_id: Id<Document>,
    },
    /// Fired by the timer armed when the relay did not create a document that
    /// holds edits: ask again (`SYNC-435`).
    CreateRetry {
        document_id: Id<Document>,
    },
    /// Fired at the end of the period of the read cursors owed: send them,
    /// one request per document (`SYNC-269`).
    CursorsDue,
    /// Fired by the timer armed when a replay ask came inside the relay's
    /// window: send the ask it held (`SYNC-188`).
    ReplayAskDue {
        document_id: Id<Document>,
    },
    /// The WebSocket `onopen` fired: the socket is now OPEN, so (re)subscriptions
    /// can be sent (they would be dropped if sent while still CONNECTING).
    WsOpened,
    /// Result of a silent token refresh triggered by a WS auth rejection (close
    /// 4401). `Renewed` means the access token was renewed and the socket can be
    /// reopened; `Failed` means a fallback re-login is needed.
    Reauthenticated {
        outcome: Reauth,
    },
    /// Fired by the timer armed when a token pair was stored: renew it
    /// ahead of its expiry (`SYNC-183`). A later pair makes the timer stale.
    RenewalDue {
        ticket: ambre_core::Seq<generation::RenewalTicket>,
    },
    /// A renewal replaced the pair in the store, on any path: arm the
    /// renewal of the new pair (`SYNC-183`).
    TokensRenewed,
    /// A renewal was refused because the user ended this session on another
    /// device (`SYNC-384`).
    SessionEnded,
    /// The account of this session is deleted, here or from another device
    /// (`SYNC-388`).
    AccountDeleted,
    /// The relay named the settings document of the account (`SETTINGS-007`).
    SettingsDocumentFound {
        document_id: Id<Document>,
    },
    /// The membership log of the channel of the call was read (`CALL-060`). `None` for a
    /// log that stands on no root (`CALL-134`).
    CallLog {
        meta: Id<Document>,
        log: Option<membership_log::Log>,
    },
    /// The call socket of the relay opened.
    CallRelayOpened,
    /// A frame of the call socket of the relay.
    CallRelay(ambre_protocol::CallServerMsg),
    /// A socket of the call closed: the call ended for this session.
    CallRelayClosed,
    /// The socket of the SFU opened.
    CallSfuOpened,
    /// A message of the socket of the SFU.
    CallSfu(ambre_protocol::SfuMsg),
    /// The switch timer of the call fired (`CALL-027`).
    CallTick,
    /// The leave of this session waited for the answer of the relay as long as it may.
    CallLeaveDue,
    /// The relay answered an ask of who is in a call, `None` on a failed read. The log of the
    /// channel comes with it when the ask read it.
    CallRosterRead {
        call: Id<ambre_core::id::Call>,
        channel: Id<ambre_core::id::Channel>,
        meta: Id<Document>,
        roster: Option<ambre_protocol::signaling::CallRoster>,
        log: Option<membership_log::Log>,
    },
    SessionReady {
        /// `None` for the silent re-login, which no request asked for.
        id: Option<Seq<Request>>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        /// Whether a reclaim took the address (`CHROME-146`).
        address: ambre_core::AddressStanding,
        master_seed: MasterSeed,
        signing_key: SigningKey,
        exchange_key: StaticSecret,
        tokens: http::TokenPair,
        /// What the device keeps of the session (`SRV-323`, `SRV-328`).
        kept: kept::Keeping,
    },
    /// A provider return was exchanged: the session's tokens, and whether the
    /// account holds its keys. No key is held yet, so no socket opens.
    ProviderSignedIn {
        id: Seq<Request>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        keys_stored: ambre_bus::KeySetup,
        tokens: http::TokenPair,
    },
    /// The keys of an account were stored: by the setup of a new account
    /// (`SYNC-261`), or by the key setup of a signed-in one (`SYNC-255`). It
    /// carries the new seed and the pair the relay bound to its signing key.
    /// It also carries who the account is.
    KeysSetUp {
        id: Seq<Request>,
        recovery_words: ambre_bus::Confidential<ambre_bus::RecoveryWords>,
        master_seed: MasterSeed,
        signing_key: SigningKey,
        exchange_key: StaticSecret,
        tokens: http::TokenPair,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        address: ambre_core::AddressStanding,
    },
    /// A recovery re-sealed the seed its words spell under the new passphrase
    /// (`SYNC-248`). It carries that seed, the pair the session holds and who
    /// the account is, so the session opens on the recovered keys
    /// (`SYNC-293`).
    AccountRecovered {
        id: Seq<Request>,
        master_seed: MasterSeed,
        signing_key: SigningKey,
        exchange_key: StaticSecret,
        tokens: http::TokenPair,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        address: ambre_core::AddressStanding,
    },
    DocumentList {
        id: Seq<Request>,
        /// The listing this answers, as `documents_asked` counted it.
        asked: Seq<crate::generation::Listing>,
        documents: Vec<DocumentSummary>,
        limits: ambre_bus::InstanceLimits,
    },
    /// The relay did what a request asked, and `evt` answers it as it is.
    Done {
        id: Seq<Request>,
        evt: RestEvent,
    },
    OpenDocumentReady {
        document_id: Id<Document>,
        /// The key the checks of the open passed, or a fresh one for a
        /// document only this client holds (`SYNC-357`).
        doc_key: crate::vouched::Vouched,
        /// The snapshot the open adopts whole, and the author its trust
        /// names (`AUTHOR-030`).
        snapshot_payload: Option<StartBlob>,
        snapshot_id: Id<Snapshot>,
        /// Highest delta `seq` folded into `snapshot_payload`, 0 when no snapshot
        /// was downloaded. The post-open `RequestMissing` starts after this seq,
        /// so the history already in the snapshot is not replayed.
        covered_seq: Seq<Relay>,
        /// Whether the relay said it keeps no snapshot of the document.
        answer: crate::document::SnapshotAnswer,
        /// The latest snapshot, when only its author confirmed it and that
        /// author is another user. `snapshot_payload` is then the reference,
        /// and this one is checked once the replay is done (`AUTHOR-022`).
        held_snapshot: Option<HeldSnapshot>,
        /// The trusted reference, fetched when `snapshot_payload` folds a
        /// delta past a cap. The open starts from it instead, and replays
        /// from its horizon (`SYNC-307`).
        fallback: Option<FallbackStart>,
        /// Document kind, carried so a not-yet-on-server doc can be lazily created
        /// with the right type on its first outbound update.
        doc_type: DocType,
        /// Whether the document already exists server-side. Local only for a
        /// doc the server answered 404 for: no WebSocket subscription yet,
        /// and the first update triggers lazy creation.
        existence: Existence,
        /// Members' Ed25519 signing keys -> canonical `Id<User>`, harvested from
        /// the same members response that carried the wrapped DocumentKey
        /// (`ambre-spec-membership.md`). Seeds `SyncDocumentState::signing_keys` so
        /// inbound ephemerals resolve to a spoof-proof author. Empty for a
        /// local-only open (no members response, hence no peers to resolve).
        signing_keys: Vec<(FixedBytes<PublicKey>, Id<User>)>,
        /// This client's own role on this document, read from its entry in the
        /// same members response (architecture). `Role::Owner` for a
        /// local-only open. Gates mutating commands in Logic as a UX measure;
        /// the server remains the sole authority.
        role: Role,
        /// The members answer says the document owes a rotation (`SYNC-128`).
        rotation_owed: ambre_core::RotationDebt,
        /// The document's key chain, as the relay serves it (`SYNC-117`).
        /// Empty for a local-only open.
        links: Vec<ambre_protocol::KeyLink>,
        /// The keys whose deltas and snapshots the document takes
        /// (`SYNC-211`). Unchecked for a local-only open.
        writers: membership_log::Writers,
        /// The place of the latest departure the open's log holds, which
        /// the key was checked against (`SYNC-222`, `SYNC-223`).
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
    },
    /// An open accepted the log of a Murmure document. Its members become
    /// roots of every later Murmure open of the session (`SYNC-237`).
    RootsVouched {
        roots: Vec<FixedBytes<ambre_core::InviterPin>>,
    },
    /// The answer to a channel listing (`SyncCommand::OpenChannel`): its
    /// documents, or why the relay refused it.
    ChannelListed {
        channel_id: Id<Channel>,
        /// The space whose catalogue the Logic thread said lists the channel.
        listed_in: Option<Id<Space>>,
        result: Result<Vec<ambre_bus::ChannelDocument>, http::HttpError>,
    },
    /// The open walked the document's log. What it says lands on the session
    /// the open made, for the channels a space lists (the Murmure spaces
    /// spec).
    LogWalked {
        document_id: Id<Document>,
        word: membership_log::SpaceWord,
        /// The heads of the log the open read (`SYNC-207`).
        heads: membership_log::ServedHeads,
    },
    /// A walk this client trusts reached a later head of the log of
    /// `document_id`: an open, a listing, or a write this client signed. The
    /// next write stands on it (audits `P26`, `P27`).
    FootingAdvanced {
        document_id: Id<Document>,
        footing: key_vouch::Footing,
    },
    /// The answer to the rotation of one public channel of a space
    /// (`SyncCommand::RotateSpace`): its new key, sealed for the catalogue.
    ChannelRotated {
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        /// The new entry, and where the log of the channel's `meta` stands
        /// once the re-key walked it.
        result: Result<(ambre_bus::SealedChannelKey, key_vouch::Footing), http::HttpError>,
    },
    /// The answer to a channel creation (`SyncCommand::CreateChannel`): the
    /// sealed key for the catalogue of a public channel.
    ChannelCreated {
        channel_id: Id<Channel>,
        result: Result<Option<ambre_bus::SealedChannelKey>, http::HttpError>,
    },
    /// The answer to a self-join (`SyncCommand::JoinChannel`).
    ChannelJoined {
        channel_id: Id<Channel>,
        result: Result<(), http::HttpError>,
    },
    /// The answer to a channel delete (`SyncCommand::DeleteChannel`).
    ChannelDeleted {
        channel_id: Id<Channel>,
        result: Result<(), http::HttpError>,
    },
    /// The documents a removal caps, as the relay listed them, before their
    /// census (`SYNC-312`, `SYNC-314`).
    CensusPlanned {
        removal: census::Removal,
        result: Result<Vec<census::Counted>, http::HttpError>,
    },
    /// The census of a removal from `channel_id` set `threads` apart: each
    /// is hidden under no proof, and the owner has not confirmed its erasure
    /// (`SYNC-333`). Nothing was posted.
    CensusUnproven {
        removal: census::Removal,
        channel_id: Id<Channel>,
        threads: Vec<Id<Document>>,
    },
    /// The answer to a channel leave (`SyncCommand::LeaveChannel`).
    ChannelLeft {
        channel_id: Id<Channel>,
        result: Result<(), http::HttpError>,
    },
    /// The answer to a segment close (`SyncCommand::CloseSegment`): the
    /// active segment after it, and whether it is the successor asked for.
    SegmentClosed {
        channel_id: Id<Channel>,
        closing: Id<Segment>,
        result: Result<http::ClosedSegmentResponse, http::HttpError>,
    },
    /// The answer to an amendments creation (`SyncCommand::CreateAmendments`):
    /// the document the relay holds for the segment.
    AmendmentsLinked {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        amendments: Id<Document>,
        result: Result<Id<Document>, http::HttpError>,
    },
    /// The answer to a thread creation (`SyncCommand::CreateThread`): the
    /// document the relay holds for the root.
    ThreadLinked {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        result: Result<
            (
                Id<Document>,
                Option<ambre_core::FixedBytes<ambre_core::Signature>>,
            ),
            http::HttpError,
        >,
    },
    /// The answer to a finalize lease request
    /// (`SyncCommand::TakeFinalizeLease`).
    FinalizeLeaseAnswered {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        result: Result<ambre_bus::LeaseAnswer, http::HttpError>,
    },
    /// The answer to a finalize commit (`SyncCommand::FinalizeSegment`).
    SegmentFinalized {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        result: Result<(), http::HttpError>,
    },
    /// The answer to a fold lease request (`SyncCommand::TakeFoldLease`).
    FoldLeaseAnswered {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        result: Result<ambre_bus::FoldAnswer, http::HttpError>,
    },
    /// The answer to a fold commit (`SyncCommand::FoldSegment`).
    SegmentFolded {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        result: Result<(), http::HttpError>,
    },
    /// A confirmation of this client settled the fold of the segment
    /// `document_id`, and the relay erased `amendments` (`SRV-211`).
    AmendmentsFolded {
        document_id: Id<Document>,
        amendments: Id<Document>,
    },
    /// The answer to a direct message request
    /// (`SyncCommand::CreateDirectMessage`): the channel the relay created
    /// under the requested id, or the one that already held its members.
    DirectMessageOpened {
        requested: Id<Channel>,
        result: Result<Id<Channel>, http::HttpError>,
    },
    /// The answer to a listing of the direct messages that wait for this
    /// user (`RestCommand::ListDirectRequests`).
    DirectRequestsListed {
        id: Option<Seq<Request>>,
        /// The listing this answers, as `direct_requests_asked` counted it.
        asked: ambre_core::Seq<generation::Listing>,
        result: Result<Vec<ambre_bus::DirectRequest>, http::HttpError>,
    },
    /// What a push request of the page came back with
    /// (`RestCommand::PushKey`, `SubscribePush`, `SetPushLevel`).
    PushAnswered {
        id: Seq<Request>,
        answer: crate::push::PushAnswer,
    },
    /// The relay's verdict on an answer to a direct message request
    /// (`RestCommand::AnswerDirectRequest`).
    DirectRequestAnswered {
        id: Seq<Request>,
        channel_id: Id<Channel>,
        answer: ambre_bus::DirectAnswer,
        outcome: ambre_bus::AnswerOutcome,
    },
    /// The answer to a listing of a space's public channels
    /// (`SyncCommand::ListSpaceChannels`).
    SpaceChannelsListed {
        space_id: Id<Space>,
        result: Result<http::SpaceChannelsResponse, http::HttpError>,
    },
    /// The answer to a listing of the user's channels
    /// (`SyncCommand::ListMemberChannels`).
    MemberChannelsListed {
        /// The listing this answers, as `member_channels_asked` counted it.
        asked: ambre_core::Seq<generation::Listing>,
        result: Result<channels::MemberListing, http::HttpError>,
    },
    /// The relay's activity answer (`SyncCommand::FetchActivity`,
    /// `SyncCommand::MarkAllRead`).
    ActivityFetched {
        /// Whether the cursors moved first.
        fetch: channels::ActivityFetch,
        result: Result<Vec<ambre_bus::DocumentActivity>, http::HttpError>,
    },
    /// The converter module's bytes, or why none came
    /// (`SyncCommand::FetchConverter`).
    ConverterFetched {
        family: ambre_core::ConverterFamily,
        result: Result<ambre_core::Payload<converter::FetchedModule>, ambre_core::ConverterRefusal>,
    },
    /// Opening a server-side document failed because its wrapped DocumentKey
    /// could not be unwrapped (wrong exchange key, tampered server row, or a
    /// genuine authorization failure). Surfaced as an `AuthError` instead of
    /// silently opening with a random key (H3).
    OpenDocumentFailed {
        document_id: Id<Document>,
        cause: OpenFailure,
    },
    /// The open of a document found no pin and no root to check its log
    /// against (`SYNC-210`, `SYNC-235`). The pins of the account may still
    /// bring one (`SYNC-433`).
    OpenUnpinned {
        document_id: Id<Document>,
        doc_type: DocType,
    },
    /// No settings document answers in this session, so no pin of the
    /// account comes (`SYNC-433`).
    NoSettings,
    /// A local-only document was lazily materialized server-side. Flushes the
    /// buffered updates and opens the WebSocket subscription.
    DocumentMaterialized {
        document_id: Id<Document>,
    },
    /// Lazy creation failed. The `creating` guard is cleared so a later update
    /// retries; the buffered updates are kept.
    DocumentCreateFailed {
        document_id: Id<Document>,
        failure: http::Failed,
    },
    HttpError {
        id: Seq<Request>,
        /// The request that failed, [`ApiRequest::Rest`] when no consumer
        /// tells it from another.
        request: ApiRequest,
        failure: ApiFailure,
    },
    /// TOFU phase 1 (`ambre-spec-key-verification.md`): the invitee was resolved and
    /// their exchange key fetched, with a formatted fingerprint. No key wrapped
    /// yet -- the Main thread decides trust before phase 2 wraps.
    InviteeKeyReady {
        id: Seq<Request>,
        document_id: Id<Document>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        email: ambre_core::Email,
        /// Whether a provider proved the address the invite names.
        email_proof: ambre_core::EmailProof,
        exchange_pub_key: FixedBytes<ambre_core::ExchangePublicKey>,
        /// The signing key the relay served beside it, which the fingerprint
        /// covers and the invite binds (audit `P44`).
        signing_pub_key: FixedBytes<ambre_core::PublicKey>,
        fingerprint: ambre_core::Opaque<ambre_core::KeyFingerprints>,
    },
    /// The key a user the client named is served with, and its fingerprint.
    /// Nothing is wrapped: the Main thread compares it with the pin first.
    MemberKeyReady {
        id: Seq<Request>,
        user_id: Id<User>,
        exchange_pub_key: FixedBytes<ambre_core::ExchangePublicKey>,
        /// The signing key the relay served beside it (audit `P44`).
        signing_pub_key: FixedBytes<ambre_core::PublicKey>,
        fingerprint: ambre_core::Opaque<ambre_core::KeyFingerprints>,
    },
    /// Invite completed: the invitee's DocumentKey was wrapped via ECDH and the
    /// server accepted the share request.
    InviteSent {
        id: Seq<Request>,
        document_id: Id<Document>,
        user_id: Id<User>,
        display_name: ambre_core::Validated<ambre_core::DisplayName>,
        /// The pin of the inviter, over its signing key and the digest of its
        /// member keys, for the invite link (`SYNC-208`, `SYNC-359`).
        inviter: FixedBytes<ambre_core::InviterPin>,
        /// The pin of the signing key the entry names for the invitee. This
        /// client signed it, so it roots the later Murmure opens (`SYNC-237`).
        invitee: FixedBytes<ambre_core::InviterPin>,
    },
    /// Key rotation initiated by this client is finished: the server has the new
    /// `doc_key_enc` entries and the new key must be swapped locally.
    RevocationComplete {
        id: Seq<Request>,
        document_id: Id<Document>,
        new_doc_key: crate::vouched::Vouched,
        /// The link the revoke left, from `new_doc_key` back to the key it
        /// replaced (`SYNC-116`).
        link: ambre_protocol::KeyLink,
    },
    /// A refresh of the member directory alone failed. A log head under
    /// check asks again at the next signed head (`SYNC-220`).
    DocumentMembersFailed {
        document_id: Id<Document>,
        /// Which listing of this document failed (`SYNC-037`).
        asked: ambre_core::Seq<generation::Listing>,
    },
    /// Member list for a document has been fetched from the server (decoded,
    /// plaintext names/emails).
    DocumentMembersReady {
        /// The request to answer, `None` for a refresh of the directory alone.
        id: Option<Seq<Request>>,
        /// Which listing of this document answered (`SYNC-037`).
        asked: ambre_core::Seq<generation::Listing>,
        document_id: Id<Document>,
        /// What the walked log says a channel listed in this space must heed.
        word: membership_log::SpaceWord,
        /// Whether the relay says the document owes a rotation (`SYNC-128`).
        rotation_owed: ambre_core::RotationDebt,
        members: Vec<MemberInfo>,
        /// Refreshed presence directory (`ambre-spec-membership.md`), harvested from
        /// the same response. Membership just changed often enough for someone to
        /// ask for the list. This is where a new member becomes resolvable and a
        /// revoked one stops. Ignored when the document is not open locally.
        signing_keys: Vec<(FixedBytes<PublicKey>, Id<User>)>,
        /// The heads of the log the same answer served (`SYNC-207`).
        heads: membership_log::ServedHeads,
        /// The keys whose deltas the document takes, from the same walk
        /// (`SYNC-211`). A newcomer's delta held for this answer lands here.
        writers: membership_log::Writers,
        /// The place of the latest departure the same walk holds. A writer
        /// whose key predates it owes a rotation, whatever the relay says
        /// of the debt (`SYNC-223`).
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
        /// The latest revoke the same walk holds, and the key it installed.
        /// A writer whose key does not lead to it holds its edits
        /// (`SYNC-224`).
        revoked: Option<membership_log::NamedKey>,
        /// Where the same walk found the log starts, against the space that
        /// lists it (`SYNC-231`).
        root: membership_log::Root,
    },
    /// A document member's role was updated server-side.
    MemberRoleUpdatedEvent {
        id: Seq<Request>,
        document_id: Id<Document>,
        user_id: Id<User>,
        role: Role,
    },
    /// A remote key rotation was performed: the new DocumentKey has been fetched
    /// and unwrapped via ECDH; the local key cache must be swapped.
    KeyRotated {
        document_id: Id<Document>,
        new_doc_key: crate::vouched::Vouched,
        /// The document's chain as the relay serves it after the rotation
        /// (`SYNC-117`).
        links: Vec<ambre_protocol::KeyLink>,
        /// The latest departure the key was checked against (`SYNC-223`).
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
    },
    /// A rotated key fetched for a document that was not open, so no check
    /// of an open ran on it (audit `W600`). It rekeys a light subscription
    /// alone; a document opened since fetches the key again (`SYNC-355`).
    UncheckedKeyRotated {
        document_id: Id<Document>,
        new_doc_key: DocumentKey,
    },
    /// This user's departure landed: the relay removed their own share
    /// (`SYNC-127`). The document closes locally.
    DocumentLeft {
        id: Seq<Request>,
        document_id: Id<Document>,
    },
    /// The document owes a rotation: a member left and nobody re-keyed since
    /// (`SYNC-128`). Found in a members answer, never guessed.
    DebtFound {
        document_id: Id<Document>,
    },
    /// This client paid the owed rotation: the relay stored `new_doc_key` for
    /// every member, and it becomes the current key (`SYNC-128`).
    DebtSettled {
        document_id: Id<Document>,
        new_doc_key: crate::vouched::Vouched,
        /// The link the rotation left (`SYNC-116`).
        link: ambre_protocol::KeyLink,
        /// The latest departure the log the payment read holds. The link
        /// signs a head past it (`SYNC-223`).
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
    },
    /// The debt was paid by someone else before this client could. Their key
    /// is fetched like any other rotation's.
    DebtGone {
        document_id: Id<Document>,
    },
    /// Paying the debt failed. The next frame tries again.
    DebtUnsettled {
        document_id: Id<Document>,
        message: String,
    },
    /// Media upload completed: the encrypted blob was PUT to S3 and the server
    /// confirmed the insertion in the `media` table.
    MediaUploaded {
        id: Seq<Request>,
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },
    /// The relay holds no upload of this user's for the blob any more.
    MediaErased {
        id: Seq<Request>,
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
    },
    /// Snapshot upload completed: the sealed blob was PUT to S3 and the server
    /// confirmed the insertion (and broadcast `SnapshotAvailable`). The returned
    /// `snapshot_id` becomes this document's current parent for future deltas.
    SnapshotUploaded {
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
    },
    /// The relay refused an upload of `document_id` on the storage cap of
    /// its owner. The worker keeps it to send again (`SYNC-341`).
    UploadCapped {
        document_id: Id<Document>,
        upload: CappedUpload,
    },
    /// A snapshot a peer announced was fetched, or could not be (`None`). Only
    /// its contents reaching the Logic thread make it a known parent
    /// (`SYNC-030`).
    SnapshotFetched {
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        /// The last delta its author says it folds in.
        covered_seq: Seq<Relay>,
        blob: Option<Payload<pipeline::FetchedBlob>>,
    },
    /// Media download completed: the encrypted blob was fetched from S3 and
    /// decrypted. `data` is the raw plaintext bytes ready for display.
    MediaDownloaded {
        id: Seq<Request>,
        document_id: Id<Document>,
        content_hash: ambre_core::Validated<ambre_core::ContentHash>,
        data: ambre_core::Payload<ambre_core::MediaBytes>,
    },
}

impl SyncEvent {
    /// The failure of the service-plane request `id`, from a relay's answer
    /// or from this device.
    pub(super) fn http_error(id: Seq<Request>, error: impl http::Reported) -> Self {
        Self::http_error_of(id, ApiRequest::Rest, error)
    }

    /// The failure of the request `id`, which a consumer tells from another
    /// as `request`.
    pub(super) fn http_error_of(
        id: Seq<Request>,
        request: ApiRequest,
        error: impl http::Reported,
    ) -> Self {
        crate::log::warning!("Sync: request {id} failed: {error}");
        Self::HttpError {
            id,
            request,
            failure: error.failure(),
        }
    }
}
