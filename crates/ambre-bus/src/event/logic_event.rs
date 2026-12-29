//! The event the Sync thread sends the Logic thread.

use super::*;

/// Whether a proved inviter pin is the one way to open its document, on a
/// device that kept none (`SYNC-432`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ProofReach {
    /// The document has a log of its own, and nothing else roots it.
    Alone,
    /// The document follows the log of its channel, or the members of its
    /// space root it (`SYNC-237`).
    Followed,
}

/// Event sent from the Sync thread to the Logic thread. Crosses the Sync-worker
/// `postMessage` boundary, hence postcard-serialized (`Serialize`/`Deserialize`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LogicEvent {
    // -- Service plane (relayed request/response) ------------------------------
    /// A [`RestEvent`] service response echoing the originating [`Request`],
    /// or `None` for an answer no request asked for.
    Rest {
        id: Option<Seq<Request>>,
        evt: RestEvent,
    },

    // -- Calls (read by the UI thread on arrival, never by Logic) ----------------
    /// A signal of the call for the peer connection of the UI thread.
    Call(crate::CallSignal),

    // -- The call message of a channel (read by Logic) --------------------------
    /// The relay seated the starter of `call`: the Logic thread posts its call message in
    /// `channel` (the Murmure calls spec).
    CallStarted {
        call: Id<ambre_core::id::Call>,
        channel: Id<ambre_core::id::Channel>,
        /// The instant of the seat, on the clock of the worker: the time of the message.
        at: ambre_core::Instant<ambre_core::Authored>,
    },
    /// The relay counted this session's leave as the last of `call`: the Logic thread writes
    /// the end into its call message (the Murmure calls spec).
    CallEnded {
        call: Id<ambre_core::id::Call>,
        channel: Id<ambre_core::id::Channel>,
        /// The instant of the answer, on the clock of the worker: the time of the end.
        at: ambre_core::Instant<ambre_core::Authored>,
    },
    /// Who is in `call`, the answer to [`crate::SyncCommand::AskCallRoster`] (the Murmure calls spec).
    CallRoster {
        call: Id<ambre_core::id::Call>,
        channel: Id<ambre_core::id::Channel>,
        members: crate::CallMembers,
    },
    /// A join of `call` waits for the `meta` document of `channel`. The Logic thread answers
    /// [`crate::SyncCommand::CallMeta`] from the channel state it opened. The relay never
    /// names that document, so it cannot seat the join under another channel's log
    /// (`CALL-149`, audit `P24`).
    CallMetaAsked {
        call: Id<ambre_core::id::Call>,
        channel: Id<ambre_core::id::Channel>,
    },

    // -- Real-time sync (server push) ------------------------------------------
    /// The identity this session writes under in a document, sent once per open
    /// (`ambre-spec-op-authorship.md`). The Logic thread sets `peer` on the
    /// document, and writes `entry` into its peer registry with its first delta.
    /// It applies no mutating command to the document before this arrives.
    SessionIdentity {
        document_id: Id<Document>,
        /// The PeerID, derived from the signing key and the session nonce.
        peer: ambre_core::PeerId,
        /// The registry entry of `peer`, which the worker signed.
        entry: ambre_core::PeerEntry,
        /// The nonce `peer` derives from. The Logic thread keeps it in the
        /// local store, so a later open can send what this session left
        /// unsent (`AUTHOR-028`).
        nonce: FixedBytes<SessionNonce>,
    },

    /// Decrypted and decompressed CRDT delta, with its signer, ready for `LoroDoc::import()`.
    RemoteUpdate {
        document_id: Id<Document>,
        delta: SignedDelta,
    },

    /// A batch of decrypted CRDT deltas to import as one merge+reseed. Emitted by a server
    /// history replay (`WsServerMsg::MissingUpdates` on (re)open). The Logic thread imports
    /// them all before repainting. A cell that only appears in the last delta does not
    /// flicker in across N intermediate re-renders (one per delta). Order is preserved
    /// (server `seq` order).
    RemoteUpdateBatch {
        document_id: Id<Document>,
        deltas: Vec<SignedDelta>,
    },

    /// Decrypted and decompressed CRDT snapshot.
    RemoteSnapshot {
        document_id: Id<Document>,
        payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
        /// The last delta `seq` it folds in, 0 when unknown. The Logic thread
        /// counts the deltas a later snapshot must hold from it (`AUTHOR-016`).
        covered_seq: Seq<Relay>,
    },

    /// A snapshot to check before anything trusts it
    /// (`ambre-spec-op-authorship.md`, `AUTHOR-016`, `AUTHOR-022`). The Logic
    /// thread compares it with the deltas it holds and answers with
    /// [`SyncCommand::SnapshotVerdict`](crate::SyncCommand::SnapshotVerdict).
    PendingSnapshot {
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        /// The last delta `seq` it claims to fold in.
        covered_seq: Seq<Relay>,
        /// Decrypted and decompressed, as in `RemoteSnapshot`.
        payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
        purpose: SnapshotPurpose,
    },

    /// A snapshot the relay dropped on a member's report.
    /// `after` says whether it was the final snapshot of a segment, which
    /// a member then finalizes again (the Murmure segments spec).
    SnapshotDropped {
        document_id: Id<Document>,
        after: ambre_core::AfterDrop,
    },

    /// A thread this client holds neither in full nor light took a delta
    /// (the Murmure threads spec). The signal names the thread alone: the
    /// Logic thread finds its channel and decides what to load.
    ThreadActivity { document_id: Id<Document> },

    /// Decrypted ephemeral data (cursor, collaborator presence). `from_user_id` is the
    /// sender's canonical `Id<User>`, resolved from the authenticated `pub_key` against the
    /// document's member list before delivery. Presence is therefore keyed by a spoof-proof
    /// per-user identity (`sync`, "Presence identity").
    RemoteEphemeral {
        document_id: Id<Document>,
        from_user_id: Id<User>,
        payload: ambre_core::Payload<ambre_core::EphemeralBytes>,
    },

    /// A peer stopped watching a document (`PRESENCE-014`): they unsubscribed, or their
    /// connection closed. `user_id` is resolved from the departing `pub_key` the relay
    /// named, by the same path an ephemeral takes. A departure therefore cannot be
    /// attributed to a peer who did not leave.
    ///
    /// Best-effort, like presence itself: a lost message leaves the peer to age out of the
    /// live set instead.
    PeerLeft {
        document_id: Id<Document>,
        user_id: Id<User>,
    },

    /// Sync read the members of an open document again, on the relay's word
    /// that they changed (`SRV-177`) or on a subscription (`SYNC-150`). The
    /// one answer that rebuilt the directory (`SYNC-037`) serves a view too,
    /// which asks for nothing more (`SYNC-151`).
    MembersChanged {
        document_id: Id<Document>,
        members: Vec<MemberInfo>,
    },

    /// The log of an open proved the pin of the document's invite link: the
    /// local store keeps it for the sessions after (`SYNC-238`).
    InviterProven {
        document_id: Id<Document>,
        /// Whether another open brings the same proof.
        rooted: ProofReach,
        inviter: ambre_core::FixedBytes<ambre_core::InviterPin>,
    },

    /// The log capped a writer below a delta the document applied: the state
    /// holds a write the log refuses (`SYNC-300`). The Logic thread drops the
    /// document and its local copy, and reads it again from the relay, where
    /// the cap holds from the start.
    DocumentReread { document_id: Id<Document> },

    /// Where the membership log of `document_id` stands for this client
    /// moved: the local store keeps it for the sessions after (`SYNC-290`).
    /// `document_id` names the log's document, the `meta` of a channel.
    LogKept {
        document_id: Id<Document>,
        kept: KeptLog,
    },

    /// The relay holds nothing of a document just opened: it said it keeps no
    /// snapshot of it, and its whole replay named no delta. It comes ahead of
    /// [`LogicEvent::DocumentReady`]. A document whose content this client
    /// could not read never raises it.
    DocumentBlank { document_id: Id<Document> },

    /// Initial hydration of a freshly opened document is complete. The Sync thread has
    /// fetched members and the latest snapshot (if any), and emitted it ahead of this
    /// event. Fires exactly once per open, for both the snapshot and the empty/brand-new
    /// paths, so the UI can dismiss its document-loading overlay. An empty document never
    /// produces a snapshot, so the overlay cannot key off `RemoteSnapshot`.
    DocumentReady {
        document_id: Id<Document>,
        /// This client's own role on the document, resolved by Sync from the
        /// members response (`architecture`). Logic keeps it beside
        /// the live `DocState` and drops mutating commands when it is not
        /// writable. The gate is UX only; the server remains the sole authority.
        role: Role,
    },

    /// This client's role on an open document changed after its open: a
    /// walk of the membership log gave it another one (`SYNC-377`, audit
    /// `W432`). Logic gates its commands on it from now on.
    DocumentRole {
        document_id: Id<Document>,
        role: Role,
    },

    /// WebSocket connection status for a document.
    ConnectionStatus {
        document_id: Id<Document>,
        connected: ambre_core::LinkState,
    },

    /// The link of the session's socket to the relay, apart from any
    /// document (`SYNC-337`). It changes when the socket opens or closes.
    RelayLink { connected: ambre_core::LinkState },

    /// The activity counted for a document not held in memory, read from the
    /// summaries alone (`RESID-005`, `RESID-014`).
    Activity {
        document_id: Id<Document>,
        counters: ambre_core::activity::ActivityCounters,
    },

    /// Another member wrote a call cue into the summary of a document not
    /// held in memory (the Murmure calls spec, the ring). The Logic thread
    /// names its channel to the view.
    CallCue {
        document_id: Id<Document>,
        cue: crate::CallCue,
    },

    /// A released document turned into a light subscription: the relay
    /// acknowledged every frame this client sent of it (`RESID-009`). Its
    /// local copy holds nothing the relay lacks (`RESID-019`).
    Released { document_id: Id<Document> },

    /// Non-fatal warning, such as a quarantine overflow or a decrypt failure.
    SyncWarning {
        document_id: Id<Document>,
        code: SyncWarningCode,
    },

    /// Whether the local edits of a document leave for the relay changed
    /// (`BUS-070`).
    Sending {
        document_id: Id<Document>,
        sending: crate::Sending,
    },

    /// The server requests a snapshot (too many accumulated deltas).
    /// The Logic thread must produce `LoroDoc::export_snapshot()` and respond
    /// with `SyncCommand::SendSnapshot { document_id, payload }`.
    SnapshotNeeded { document_id: Id<Document> },

    /// A member has been revoked and consolidation is complete.
    /// Translated from `WsServerMsg::KeyRotationRequired` by the Sync thread
    /// **after** the rotation is complete (new keys in DB). Server-initiated:
    /// the Logic thread may trigger a snapshot to seal the state.
    MemberRevoked {
        document_id: Id<Document>,
        revoked_user_id: Id<User>,
    },

    /// A document entered or left the trash, or its open met one there
    /// (`SYNC-387`). Sync dropped its session on it.
    DocumentTrash {
        document_id: Id<Document>,
        state: crate::rest::TrashState,
    },

    /// The relay no longer holds a document this client held: a delta to it
    /// was refused as not found. Sync dropped it. The Logic thread settles
    /// what the document stood for, such as amendments a fold erased.
    DocumentGone { document_id: Id<Document> },

    /// This client rotated the key of a document: a revocation or an owed
    /// rotation it paid. The Logic thread closes the active segment of the
    /// channel whose `meta` it is, so the successor opens under the new key.
    KeyRotated { document_id: Id<Document> },

    /// A document was shared with this user (server push on `user:{id}`,
    /// translated from `WsServerMsg::DocumentShared`). The Logic thread forwards
    /// it to the UI, which refreshes its document list and notifies the user.
    DocumentShared {
        document_id: Id<Document>,
        doc_type: DocType,
    },

    // -- Channels (Murmure) -----------------------------------------------------
    /// The documents a channel groups, answering
    /// [`SyncCommand::OpenChannel`](crate::SyncCommand::OpenChannel).
    ChannelDocuments {
        channel_id: Id<Channel>,
        documents: Vec<ChannelDocument>,
    },
    /// The relay refused the listing for another cause, or it could not be
    /// read.
    ChannelOpenFailed {
        channel_id: Id<Channel>,
        failure: ApiFailure,
    },
    /// The relay refused the listing for want of membership: the user is no
    /// member of the channel any more, or it is gone (`SRV-103`).
    ChannelRefused { channel_id: Id<Channel> },
    /// The relay's activity answer, per segment and thread of every channel
    /// of the user (`SRV-109`), answering [`SyncCommand::FetchActivity`] and
    /// [`SyncCommand::MarkAllRead`](crate::SyncCommand::MarkAllRead).
    ///
    /// [`SyncCommand::FetchActivity`]: crate::SyncCommand::FetchActivity
    ChannelActivity { documents: Vec<DocumentActivity> },
    /// The relay moved every read cursor of the user, and the activity that
    /// follows was sent just before. It answers
    /// [`SyncCommand::MarkAllRead`](crate::SyncCommand::MarkAllRead).
    EverythingRead,
    /// The relay holds the new channel, answering
    /// [`SyncCommand::CreateChannel`](crate::SyncCommand::CreateChannel).
    /// `key` is the channel key sealed under the space key, for the catalogue
    /// of a public channel. Absent for a private one.
    ChannelCreated {
        channel_id: Id<Channel>,
        key: Option<SealedChannelKey>,
    },
    /// The relay closed `closing`, answering
    /// [`SyncCommand::CloseSegment`](crate::SyncCommand::CloseSegment).
    /// `active` is the successor the relay registered. `successor` says
    /// whether it is the one this client asked for. A close that lost its race
    /// names the winner's, and the Sync worker deleted its own.
    SegmentClosed {
        channel_id: Id<Channel>,
        closing: Id<Segment>,
        active: Id<Segment>,
        successor: Successor,
    },
    /// The relay refused the close of `closing`, or never answered it.
    SegmentCloseFailed {
        channel_id: Id<Channel>,
        closing: Id<Segment>,
        failure: ApiFailure,
    },
    /// The relay registered `amendments` for the locked `segment`, answering
    /// [`SyncCommand::CreateAmendments`](crate::SyncCommand::CreateAmendments).
    /// A registration that lost its race names the winner's, and the Sync
    /// worker deleted its own (`SRV-202`).
    AmendmentsLinked {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        amendments: Id<Document>,
    },
    /// The relay refused the creation or the registration of `amendments`
    /// for `segment`, or never answered it.
    AmendmentsLinkFailed {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        amendments: Id<Document>,
        failure: ApiFailure,
    },
    /// The relay registered `thread` for `root`, a message of `segment`,
    /// answering [`SyncCommand::CreateThread`](crate::SyncCommand::CreateThread).
    /// A registration that lost its race names the winner's, and the Sync
    /// worker deleted its own (`SRV-214`). `receipt` is the relay's
    /// signature over the link, which the root keeps (`SRV-363`). It also
    /// answers [`SyncCommand::FreshenReceipt`](crate::SyncCommand::FreshenReceipt)
    /// with a fresh receipt that counts (`SYNC-334`).
    ThreadLinked {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
    },
    /// A receipt proves the relay linked `thread`, the thread of `root` in
    /// `channel_id`, under the link key of this client. It answers
    /// [`SyncCommand::CheckThread`](crate::SyncCommand::CheckThread)
    /// (`SYNC-372`).
    ThreadVouched {
        channel_id: Id<Channel>,
        root: Id<Message>,
        thread: Id<Document>,
    },
    /// The registry entries of `document_id` the Sync worker checked under
    /// the walked log, which now resolve their PeerID to their user. It
    /// answers [`SyncCommand::CheckPeers`](crate::SyncCommand::CheckPeers)
    /// (`AUTHOR-043`).
    PeersVouched {
        document_id: Id<Document>,
        entries: Vec<(ambre_core::PeerId, ambre_core::PeerEntry)>,
    },
    /// The relay refused the creation or the registration of `thread` for
    /// `root`, or never answered it.
    ThreadLinkFailed {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        failure: ApiFailure,
    },
    /// The relay's answer to
    /// [`SyncCommand::TakeFinalizeLease`](crate::SyncCommand::TakeFinalizeLease).
    FinalizeLeaseAnswered {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        answer: LeaseAnswer,
    },
    /// The relay accepted the final snapshot of `segment`, answering
    /// [`SyncCommand::FinalizeSegment`](crate::SyncCommand::FinalizeSegment).
    SegmentFinalized {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
    },
    /// A lease request or a commit of `segment` failed. `end` says whether
    /// this copy holds an edit the relay refused, so it never finalizes the
    /// segment: another member does.
    SegmentFinalizeFailed {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        end: ambre_core::FinalizeEnd,
        failure: ApiFailure,
    },
    /// The relay's answer to
    /// [`SyncCommand::TakeFoldLease`](crate::SyncCommand::TakeFoldLease).
    FoldLeaseAnswered {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        answer: FoldAnswer,
    },
    /// The relay took the fold snapshot of `segment`, answering
    /// [`SyncCommand::FoldSegment`](crate::SyncCommand::FoldSegment).
    SegmentFolded {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
    },
    /// A fold lease request or a fold commit of `segment` failed.
    SegmentFoldFailed {
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        failure: ApiFailure,
    },
    /// This client's confirmation made a fold snapshot of the segment
    /// `document_id` final, and the relay erased `amendments`, which it
    /// folds in whole (`SRV-211`).
    AmendmentsFolded {
        document_id: Id<Document>,
        amendments: Id<Document>,
    },
    /// The relay refused deltas of `document_id` for its lock. `deltas` are
    /// the Loro updates this client sent from the first one refused, in the
    /// order they left. None of them reached another member, and none leaves
    /// again: the new messages they carry go to the active segment.
    DeltasLocked {
        document_id: Id<Document>,
        deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    },
    /// The relay refused the Loro updates of the channel document
    /// `document_id` on the storage cap of its owner. They are the ones this
    /// client sent from the first one refused, in the order they left. The
    /// Sync worker holds them (`SYNC-338`) until the Logic thread takes them
    /// back with
    /// [`SyncCommand::DropCapped`](crate::SyncCommand::DropCapped)
    /// (the Murmure composer spec).
    DeltasCapped {
        document_id: Id<Document>,
        deltas: Vec<ambre_core::Payload<ambre_core::DeltaBytes>>,
    },
    /// A public channel of the space has a new key, sealed under the current
    /// space key, answering
    /// [`SyncCommand::RotateSpace`](crate::SyncCommand::RotateSpace). The
    /// catalogue entry takes it in place of the old one.
    ChannelKeyResealed {
        space_id: Id<Space>,
        channel_id: Id<Channel>,
        key: SealedChannelKey,
    },
    /// The user is a member of the channel, answering
    /// [`SyncCommand::JoinChannel`](crate::SyncCommand::JoinChannel).
    ChannelJoined { channel_id: Id<Channel> },
    /// The relay holds the direct message of the requested members,
    /// answering
    /// [`SyncCommand::CreateDirectMessage`](crate::SyncCommand::CreateDirectMessage).
    /// `channel_id` is the requested one when the relay created it, and the
    /// existing one's otherwise.
    DirectMessageOpened {
        requested: Id<Channel>,
        channel_id: Id<Channel>,
    },
    /// The relay put the channel in the trash, answering
    /// [`SyncCommand::DeleteChannel`](crate::SyncCommand::DeleteChannel).
    ChannelDeleted { channel_id: Id<Channel> },
    /// The relay removed this user from the channel, answering
    /// [`SyncCommand::LeaveChannel`](crate::SyncCommand::LeaveChannel).
    ChannelLeft { channel_id: Id<Channel> },
    /// The census of `removal` found `threads` hidden, under no proof and no
    /// erasure, and posted nothing (`SYNC-333`). The failure of `removal`
    /// follows. The owner confirms their erasure, and the removal runs again
    /// with them in its `erase`.
    ThreadsUnproven {
        channel_id: Id<Channel>,
        removal: ChannelRemoval,
        threads: Vec<Id<Document>>,
    },
    /// A creation, a join, a delete or a leave failed, and the relay changed
    /// nothing.
    ChannelRequestFailed {
        channel_id: Id<Channel>,
        failure: ApiFailure,
    },
    /// The channels the relay holds as public in the space, answering
    /// [`SyncCommand::ListSpaceChannels`](crate::SyncCommand::ListSpaceChannels).
    /// `trashed` lists those that wait in the trash (`SRV-502`).
    SpaceChannels {
        space_id: Id<Space>,
        channels: Vec<Id<Channel>>,
        trashed: Vec<Id<Channel>>,
    },
    /// Every channel and every space this user is a member of, answering
    /// [`SyncCommand::ListMemberChannels`](crate::SyncCommand::ListMemberChannels).
    /// A space lists here with no channel of the user in it. `names` holds
    /// each name the Sync worker opened beside a `meta`, and `peers` the
    /// other members of each direct message, by display name. `metas`
    /// names the `meta` of each channel whose key the worker holds.
    MemberChannels {
        channels: Vec<crate::MemberChannel>,
        spaces: Vec<Id<Space>>,
        names: Vec<crate::ChannelName>,
        peers: Vec<crate::DirectPeers>,
        metas: Vec<crate::ChannelMeta>,
    },

    // -- Errors ----------------------------------------------------------------
    /// A document could not open: its wrapped key did not unwrap, or the
    /// session was not ready. Nothing of it is held. The Logic thread ends
    /// the channel or space opening that asked for it, or hands the failed open
    /// to the UI.
    DocumentOpenFailed {
        document_id: Id<Document>,
        cause: OpenFailure,
    },
    /// Authentication error: an incorrect passphrase, corrupted data or a
    /// failed request.
    AuthError { cause: AuthFailure },

    /// Generic error for any REST/WS operation. `request` identifies the source command
    /// (for example, [`ApiRequest::ListDocuments`]), and `failure` says whether the relay
    /// answered and with what.
    ///
    /// `id` echoes the originating [`Request`] when the failed command carried one (a
    /// `SyncCommand::Rest`). The dispatcher can then route a correlated failure back to
    /// the issuing document. In `toile-media`, a failed media upload must reach the
    /// pending import waiting on it. `None` for a spontaneous error with no originating
    /// request.
    ApiError {
        id: Option<Seq<Request>>,
        request: ApiRequest,
        failure: ApiFailure,
    },

    /// A revocation went through, and the new key of `document_id` could not
    /// be wrapped for `members`: their exchange keys do not read. They lost
    /// the document, and the user who revoked reads who (`SYNC-043`).
    KeyNotShared {
        document_id: Id<Document>,
        members: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    },

    /// The relay refused a request or the socket because the account still owes
    /// its key setup. Stands in for the generic error such a refusal would
    /// otherwise raise (`ambre-spec-sync.md`, `SYNC-134`).
    SetupRequired,

    /// The relay speaks a newer wire version than this build. Only an update
    /// cures it, so the socket stays closed (`ambre-spec-sync.md`, `SYNC-137`).
    UpdateRequired,

    // -- The converter modules -------------------------------------------------
    /// The converter module of `family`, fetched and checked against the
    /// build's digest of that family (`ARCH-080`). Answers
    /// [`crate::SyncCommand::FetchConverter`].
    ConverterFetched {
        family: ambre_core::ConverterFamily,
        module: ambre_core::Payload<ambre_core::ConverterModule>,
    },
    /// The converter module of `family` did not arrive, or its bytes are not
    /// the ones the build names. Answers [`crate::SyncCommand::FetchConverter`].
    ConverterRefused {
        family: ambre_core::ConverterFamily,
        cause: ambre_core::ConverterRefusal,
    },
}
