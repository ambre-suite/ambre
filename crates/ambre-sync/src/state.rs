//! The owner type of the worker, [`SyncState`].
//!
//! Sync logic -- runs in its OWN wasm instance, a dedicated Web Worker with its
//! own linear memory. It is separate from the Main instance (UI + Logic). The
//! worker shell lives in `ambre-sync-worker`; this crate owns `SyncState` and
//! the select loop ([`run_wasm`]).
//!
//! Responsibilities:
//!   - Own ALL cryptographic material (MasterSeed, DocumentKeys) -- never leaves
//!     this thread.
//!   - Own the single session-level WebSocket (one WS, N document subscriptions).
//!   - Perform HTTP REST calls (fetch via gloo-net).
//!   - Encrypt/decrypt/compress/decompress every outbound and inbound payload.
//!
//! Out of scope:
//!   - CRDT mutations -- exclusively in ambre-logic.
//!   - Rendering, input -- exclusively in the UI Thread.
//!
//! Transport: inbound `SyncCommand`s arrive over `postMessage` from the Main
//! instance, decoded by `ambre-sync-worker` and fed into [`run_wasm`] via an
//! in-worker `ambre_bus::conduit::unbounded` queue. Outbound `LogicEvent`s are
//! emitted through a [`LogicSink`] (the worker posts them back to Main via
//! `postMessage`).
//!
//! This is a SINGLE worker: the internal event bus and the command queue both
//! have their producer and consumer on it. The select loop awaits both queues'
//! `recv`; the worker's JS event loop stays free for WebSocket / fetch.
//!
//! WebSocket topology (when implemented):
//!   ONE WebSocket per session, opened at Unlock, closed at Logout.
//!   OpenDocument / CloseDocument -> Subscribe / Unsubscribe on the shared WS.
//!   All documents are demultiplexed by document_id on incoming WsServerMsg.

use super::*;

ambre_core::define_flag! {
    /// Whether the relay refused the socket for a key setup still owed
    /// (`SYNC-133`).
    pub(super) enum KeySetupDebt {
        /// No key setup is owed: a timer or a renewal may reopen the socket.
        Settled,
        /// The relay refused the socket until a session with keys is stored.
        Owed,
    }

    /// Whether the relay speaks a newer wire version than this build
    /// (`SYNC-137`).
    pub(super) enum ClientUpdate {
        /// The build reads the wire of the relay.
        Current,
        /// Only a reload onto the new client cures the socket.
        Owed,
    }

    /// Whether this device ever walked the membership log of a document, in
    /// this session or an earlier one (`SYNC-381`).
    pub(super) enum LogWalk {
        /// No walk is kept: the relay may never have held it.
        Never,
        /// The relay served its log once.
        Walked,
    }

    /// Whether the path back to the Logic thread holds the socket closed
    /// (`SYNC-059`).
    pub(super) enum InboundHold {
        /// The socket may read the relay.
        Released,
        /// The path back is full: the socket stays closed.
        Held,
    }
}

/// The document sync sessions a Sync worker holds open.
pub enum OpenDocuments {}

impl ambre_core::NarrowCount for OpenDocuments {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("OpenDocuments");
}

/// The sockets the native mock transport opened.
#[cfg(not(target_arch = "wasm32"))]
pub(super) enum SocketOpens {}

#[cfg(not(target_arch = "wasm32"))]
impl ambre_core::NarrowCount for SocketOpens {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SocketOpens");
}

/// Whether a client frame carries a sealed payload, which only the seal may
/// build (`SYNC-001`).
fn carries_payload(msg: &WsClientMsg) -> bool {
    matches!(
        msg,
        WsClientMsg::Update(_) | WsClientMsg::Routed { .. } | WsClientMsg::Ephemeral(_)
    )
}

pub struct SyncState {
    /// Outbound sink: Sync -> Logic thread (postMessage in the worker).
    pub(super) logic_tx: LogicSink,
    /// Base URL for REST API calls (for example `"api.ambre.app"`).
    pub(super) api_base: crate::http::Url<crate::http::RelayHost>,
    /// URL scheme: `Http` on localhost, `Https` otherwise.
    pub(super) url_scheme: crate::http::UrlScheme,
    /// Access + refresh tokens returned by login/setup and rotated by HTTP 401
    /// retry helpers. Kept in worker memory only.
    pub(super) tokens: http::TokenStore,
    /// The session this device keeps across a page reload (`SRV-323`).
    pub(super) kept: kept::KeptSession,
    /// Authenticated user id, set after a sign-in, an unlock or a key setup.
    pub(super) user_id: Option<Id<User>>,
    /// The name and the address of that user, of a session this device keeps
    /// or not.
    pub(super) profile: Option<kept::KeptProfile>,

    // -- Session-level crypto (derived once at Unlock, zeroized at Logout) ----
    pub(super) master_seed: Option<MasterSeed>,
    /// Ed25519 signing key, derived from the master seed. Signs every outbound
    /// envelope; its public half is the author identity in `public_data`.
    pub(super) signing_key: Option<SigningKey>,
    /// X25519 exchange key, derived from the master seed. Used to wrap/unwrap
    /// document keys when sharing (invite + key rotation on revoke).
    pub(super) exchange_key: Option<StaticSecret>,
    /// The digest of this user's exchange key and post-quantum keys, which
    /// an entry about this user signs (`SYNC-369`). Derived with the keys.
    pub(super) member_keys: Option<FixedBytes<ambre_core::MemberKeysDigest>>,
    /// The X-Wing key this client opens a copy of version 2 with
    /// (`SYNC-345`). Derived with the keys, dropped at the sign-out.
    pub(super) xwing_key: Option<std::rc::Rc<ambre_crypto::XWingKey>>,
    /// The `meta` documents of the public channels a catalogue lists, with
    /// that space, as the Logic thread reports them on each open. Their logs
    /// admit a self-join (`SYNC-106`) and heed their space; no other log
    /// does either.
    pub(super) self_join_logs: HashMap<Id<Document>, Id<Space>>,
    /// The `meta` of each open document of a channel, as the Logic thread
    /// read it from the sealed state of the channel. That `meta`'s log and
    /// links vouch for the key and the writers of the document (`SYNC-229`).
    pub(super) channel_metas: HashMap<Id<Document>, Id<Meta>>,
    /// The space whose catalogue lists each channel, as the Logic thread
    /// last said it at an open or a later mark (`SYNC-106`, `SYNC-230`).
    pub(super) listed_channels: HashMap<Id<Channel>, Id<Space>>,
    /// The `meta` of each channel a listing answered, so a later mark finds
    /// the log it applies to (`SYNC-230`).
    pub(super) listing_metas: HashMap<Id<Channel>, Id<Document>>,
    /// The `meta` and the space of each public channel this client is
    /// creating, until the relay answers. A created one's log admits a
    /// self-join at once, as its catalogue lists it (`SYNC-190`).
    pub(super) creating_public: HashMap<Id<Channel>, (Id<Document>, Id<Space>)>,
    /// The rotations this admin client drives after a leave, per space
    /// document (the Murmure spaces spec).
    pub(super) space_rotations: HashMap<Id<Document>, space_rotation::SpaceRotation>,
    /// Where each membership log stands for this client, per log document:
    /// the `meta` of a channel, or the document itself. Every footing a
    /// document lands also lands here, and outlives the close of that
    /// document. So a re-key of a channel this client walked earlier in the
    /// session stands on the latest head it walked or signed (audit `P27`).
    pub(super) log_footings: HashMap<Id<Document>, key_vouch::Footing>,
    /// The keys each user's fingerprint covered when this session last showed
    /// it (audit `P44`). An invite of that user refuses another signing key
    /// beside the exchange key the user confirmed.
    pub(super) shown_identities: HashMap<Id<User>, ambre_crypto::IdentityKeys>,
    /// Where each log stood when this client last accepted a key of it, by
    /// the log's document. It holds this session and the kept ones before it
    /// (`SYNC-290`). A listed name opens under the key it names alone
    /// (`SYNC-291`).
    pub(super) kept_logs: HashMap<Id<Document>, ambre_bus::KeptLog>,
    /// The links each log's latest open or rotation in this session held,
    /// by the log's document. A listed name sealed before the last rotation
    /// opens through them, with no request (`SYNC-302`).
    pub(super) kept_chains: HashMap<Id<Document>, chain::Chain>,

    // -- Single multiplexed WebSocket -----------------------------------------
    pub(super) ws: Option<WebSocket>,
    /// JS closures attached to the WebSocket (onmessage / onclose / onerror).
    /// Kept alive to prevent GC. Each is type-erased to `JsValue` because the
    /// callback signatures differ (MessageEvent / CloseEvent / Event).
    pub(super) _onmessage: Option<Closure<dyn FnMut(JsValue)>>,
    pub(super) _onclose: Option<Closure<dyn FnMut(JsValue)>>,
    pub(super) _onerror: Option<Closure<dyn FnMut(JsValue)>>,
    pub(super) _onopen: Option<Closure<dyn FnMut(JsValue)>>,
    /// The link of the socket the worker last reported, `None` before the
    /// first report (`SYNC-337`).
    pub(super) relay_link: Option<ambre_core::LinkState>,
    /// Closure kept alive for the pending reconnect `setTimeout`, if any.
    pub(super) _reconnect_timer: Option<Closure<dyn FnMut()>>,
    /// The socket's reconnect state: the backoff and its deadline. A relay
    /// that rejects the upgrade (for example a 429) is not hammered.
    pub(super) lifecycle: lifecycle::Lifecycle,
    /// The wall clock the lifecycle reads. A host test swaps in one it
    /// advances by hand.
    pub(super) clock: Rc<dyn Fn() -> ambre_core::Instant<ambre_core::UnixMs>>,
    /// The renewal of the access token ahead of its expiry (`SYNC-183`).
    pub(super) renewal: renewal::Renewal,
    /// The gate every renewal passes, shared by each [`http::AuthContext`]
    /// this state hands out: two renewals never run at once (`SYNC-184`).
    renewing: Rc<futures_util::lock::Mutex<()>>,
    /// The tokens each renewal ahead of the expiry was asked for, on the
    /// native build, which sends no request: a host test reads them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) renewals_ahead: Vec<http::Credential<http::AccessToken>>,
    /// Set when the relay refused the socket for a key setup still owed, and
    /// cleared once a session with keys is stored. While set, no timer or
    /// renewal reopens the socket (`SYNC-133`).
    pub(super) setup_owed: KeySetupDebt,
    /// Set when the relay speaks a newer wire version than this build. Never
    /// cleared: only a reload onto the new client cures it (`SYNC-137`).
    pub(super) update_owed: ClientUpdate,
    /// Set while the path back to the Logic thread is full. The socket stays
    /// closed until the Main relay releases it (`SYNC-059`).
    pub(super) inbound_held: InboundHold,
    /// Updates sealed while the socket is held closed, as wire frames in order.
    /// Sent once it reopens, so a hold loses no edit of this user.
    pub(super) held_outbox: RefCell<Vec<Payload<ambre_protocol::WireFrame>>>,
    /// The stops of each document's replay since the socket last opened.
    /// Cleared on every open (`SYNC-153`, `SYNC-154`).
    pub(super) replay_stops: HashMap<Id<Document>, websocket::ReplayStops>,
    /// The read cursors owed the relay, sent together at the end of each
    /// period (`SYNC-269`).
    pub(super) owed_cursors: cursors::OwedCursors,
    /// The last replay of each document this socket asked, and the ask held
    /// past the relay's window. Cleared on every open (`SYNC-188`).
    pub(super) replay_asks: RefCell<HashMap<Id<Document>, websocket::ReplayAsk>>,
    /// The ticket of the last replay timer armed. It only grows, so a timer
    /// armed before a reset never matches one armed after it.
    pub(super) replay_ticket: ambre_core::Issuer<generation::ReplayTicket>,
    /// The ticket of the last resend timer armed. It only grows, like
    /// `replay_ticket` (`SYNC-159`).
    pub(super) resend_ticket: ambre_core::Issuer<generation::ResendTicket>,
    /// Sockets opened on the native mock transport, which has no socket to
    /// inspect: a host test reads it to tell a retry from none.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) socket_opens: Count<SocketOpens>,
    /// The listings of the user's channels asked so far. Each answer is
    /// whole, so only the latest one is handed on: an older one that
    /// crossed it would drop a channel just added.
    pub(super) member_channels_asked: ambre_core::Issuer<generation::Listing>,
    /// The listings of the direct message requests asked, so only the
    /// answer to the latest counts.
    pub(super) direct_requests_asked: ambre_core::Issuer<generation::Listing>,
    /// The listings of the documents of the user asked. An older one that
    /// answers last would bring back a document just deleted (`SYNC-405`).
    pub(super) documents_asked: ambre_core::Issuer<generation::Listing>,
    /// The push subscription the relay stored this device under, which each
    /// socket names after its token (`PUSH-008`). In memory alone: the page
    /// subscribes again at each start.
    pub(super) push_device: Option<ambre_core::id::Id<ambre_core::id::PushSubscription>>,
    /// The key of each channel's `meta` the latest listing wrapped for this
    /// user. A channel never opened is watched under it (the Murmure
    /// notifications spec).
    pub(super) listed_keys: HashMap<Id<Channel>, (Id<Meta>, DocumentKey)>,
    /// The writers of the last log this client walked, by log document. It
    /// outlives the close of the document, until sign-out. A listed name is
    /// checked against it (`SYNC-135`).
    pub(super) walked_writers: HashMap<Id<Document>, membership_log::Writers>,
    /// The channel key the catalogue entry of each listed channel holds,
    /// which every open of the channel trusts (`SYNC-299`).
    pub(super) catalogue_pins: HashMap<Id<Channel>, key_vouch::CataloguePin>,
    /// The documents of spaces this client created and the relay does not
    /// hold yet. Their lazy creation marks them spaces (`SYNC-170`).
    pub(super) new_spaces: HashSet<Id<Document>>,
    /// The public channel creations that wait for the document of their
    /// space to reach the relay, by that document. Each runs once the relay
    /// holds it, and fails if its creation fails (`SYNC-189`).
    pub(super) held_creations: HashMap<Id<Document>, Vec<SyncCommand>>,
    /// The call this session is in, one at a time (`CALL-004`).
    pub(super) call: Option<call_link::CallLink>,
    /// A join that waits for the `meta` document of its channel.
    pub(super) call_joining: Option<call_link::Joining>,
    /// The ports the join commands brought, which the worker entry fills.
    pub(super) call_ports: call_link::CallPorts,
    /// The membership log of each channel whose calls a reader asks about, by its `meta`
    /// document (the Murmure calls spec).
    pub(super) roster_logs: HashMap<Id<Document>, membership_log::Log>,
    /// The calls the host build was asked about, in order, for a test to read.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) roster_asks: Vec<Id<ambre_core::id::Call>>,

    // -- In-memory WS transport (test-only, off) -------------------------------
    pub(super) mock_ws_tx:
        Option<ambre_bus::conduit::UnboundedSender<Payload<ambre_protocol::WireFrame>>>,

    // -- Internal event queue (carries WS frames + HTTP results into the     --
    // -- non-blocking select loop; producer and consumer are the same worker)  --
    pub(super) event_tx: Option<ambre_bus::conduit::UnboundedSender<SyncEvent>>,
    /// The event queue of the next session, once a sign-out ended this one.
    /// The loop reads it from then on and drops the queue that ended, so a
    /// task of the ended session answers into nothing (audit `W204`).
    pub(super) next_events: Option<ambre_bus::conduit::Receiver<SyncEvent>>,

    // -- Per-document sync sessions --------------------------------------------
    pub(super) documents: HashMap<Id<Document>, SyncDocumentState>,

    // -- Document metadata (in-memory mirror for mock mode) --------------------
    pub(super) doc_metadata:
        HashMap<Id<Document>, (DocType, ambre_core::Validated<ambre_core::Name>)>,

    /// Opens received before the session keys were ready (for example a deep-link
    /// refresh dispatches `OpenDocument` at frame 0, before `DevLogin` lands). Held
    /// here and replayed by [`flush_pending_opens`](Self::flush_pending_opens) once
    /// the session is established. The document then fetches its real key and
    /// hydrates instead of opening local-only with a throwaway key.
    pub(super) pending_opens: Vec<(Id<Document>, DocType)>,

    /// The removals that wait on the census of their documents
    /// (`SYNC-312`, `SYNC-314`).
    pub(super) censuses: Vec<census::Census>,
    /// The documents a census opened that the Logic thread does not hold.
    /// What their opens would tell the Logic thread reaches the census
    /// alone.
    pub(super) census_docs: HashSet<Id<Document>>,
    /// What each document a census awaits said, held until the event that
    /// raised it is handled whole.
    pub(super) census_signals: RefCell<Vec<(Id<Document>, census::Signal)>>,

    /// The inviter each document's invite link pinned, for the session
    /// (`SYNC-205`). A pin outlives a close, so a later open of the document
    /// in the session checks the same log against it.
    pub(super) pinned_inviters: HashMap<Id<Document>, FixedBytes<ambre_core::InviterPin>>,
    /// The opens that wait for the pins of the account (`SYNC-425`).
    pub(super) account_pins: account_pins::AccountPins,
    /// The roots of every Murmure open of the session (`SYNC-235`). They hold
    /// the inviter a Murmure link pinned (`SYNC-236`), and the members of
    /// each Murmure log an open accepted (`SYNC-237`). The set only grows.
    pub(super) murmure_roots: HashSet<FixedBytes<ambre_core::InviterPin>>,

    /// The documents an open named under a type other than Murmure, for the
    /// session (`SYNC-260`). The relay writes the Murmure label, and a
    /// Murmure open checks its key against a channel's log, not the log of
    /// the document. So no Murmure open installs a key on one of these.
    pub(super) typed_opens: HashSet<Id<Document>>,

    /// Outbound updates produced before the session keys / document were ready.
    /// The user edits a restored cell in the milliseconds after F5, while
    /// `DevLogin` is still in flight. Held here instead of dropped, and flushed
    /// once the document is open. A server-side doc flushes after its
    /// `RequestMissing` replay, so `local_clock` has caught up to the server and
    /// no CLOCK_MISMATCH occurs. A local-only doc flushes right when it opens.
    /// Each keeps the summary it was sent with.
    pub(super) pending_pre_session_updates: Vec<(
        Id<Document>,
        ambre_core::Payload<ambre_core::DeltaBytes>,
        Option<ActivitySummary>,
    )>,

    /// Each open the relay has not answered yet, and the horizon of a release
    /// asked in the meantime. An edit of such a document waits for the answer
    /// (`SYNC-379`), and so does its release (`RESID-009`).
    pub(super) opening: HashMap<Id<Document>, Option<Seq<Relay>>>,

    /// The session nonce of each open document, drawn when it opens and dropped
    /// when it closes (`AUTHOR-002`). Every update this session seals for the
    /// document carries it (`SYNC-112`).
    pub(super) session_nonces: HashMap<Id<Document>, FixedBytes<SessionNonce>>,

    /// The documents the Logic thread evicted, each kept as a light
    /// subscription (`RESID-004`).
    pub(super) light: HashMap<Id<Document>, light::LightSubscription>,

    /// The clocks a reopen of an evicted document resumes with: what its
    /// local copy folds, until its open lands (`SYNC-300`, `RESID-010`).
    pub(super) resumed_clocks: HashMap<Id<Document>, Applied>,

    /// Last dev username seen on `DevLogin`, kept so the WS reauth path can
    /// silently re-login if the refresh token is also dead. That happens when
    /// the server restarts with a fresh JWT key and an empty Redis. `None` in a
    /// real (non-dev) session, where reauth relies solely on the refresh token.
    #[cfg(feature = "dev-login")]
    pub(super) dev_username: Option<ambre_core::Validated<ambre_core::DisplayName>>,
}

impl SyncState {
    /// A signed-out worker state: the session's tokens arrive with a sign-in.
    pub fn new(logic_tx: LogicSink, api_base: Url<RelayHost>) -> Self {
        let url_scheme = crate::http::UrlScheme::of(&api_base);
        Self {
            logic_tx,
            api_base,
            url_scheme,
            tokens: Rc::new(RefCell::new(None)),
            user_id: None,
            profile: None,
            master_seed: None,
            signing_key: None,
            exchange_key: None,
            member_keys: None,
            xwing_key: None,
            self_join_logs: HashMap::new(),
            channel_metas: HashMap::new(),
            listed_channels: HashMap::new(),
            listing_metas: HashMap::new(),
            creating_public: HashMap::new(),
            space_rotations: HashMap::new(),
            log_footings: HashMap::new(),
            shown_identities: HashMap::new(),
            kept_logs: HashMap::new(),
            kept_chains: HashMap::new(),
            ws: None,
            _onmessage: None,
            _onclose: None,
            _onerror: None,
            _onopen: None,
            relay_link: None,
            _reconnect_timer: None,
            lifecycle: lifecycle::Lifecycle::default(),
            clock: lifecycle::system_clock(),
            renewal: renewal::Renewal::default(),
            kept: kept::KeptSession::default(),
            renewing: Rc::new(futures_util::lock::Mutex::new(())),
            #[cfg(not(target_arch = "wasm32"))]
            renewals_ahead: Vec::new(),
            setup_owed: KeySetupDebt::Settled,
            update_owed: ClientUpdate::Current,
            inbound_held: InboundHold::Released,
            held_outbox: RefCell::new(Vec::new()),
            replay_stops: HashMap::new(),
            owed_cursors: cursors::OwedCursors::default(),
            replay_asks: RefCell::new(HashMap::new()),
            replay_ticket: ambre_core::Issuer::default(),
            resend_ticket: ambre_core::Issuer::default(),
            #[cfg(not(target_arch = "wasm32"))]
            socket_opens: Count::ZERO,
            member_channels_asked: ambre_core::Issuer::default(),
            direct_requests_asked: ambre_core::Issuer::default(),
            documents_asked: ambre_core::Issuer::default(),
            push_device: None,
            listed_keys: HashMap::new(),
            walked_writers: HashMap::new(),
            catalogue_pins: HashMap::new(),
            new_spaces: HashSet::new(),
            held_creations: HashMap::new(),
            call: None,
            call_joining: None,
            call_ports: call_link::CallPorts::default(),
            roster_logs: HashMap::new(),
            #[cfg(not(target_arch = "wasm32"))]
            roster_asks: Vec::new(),
            mock_ws_tx: None,
            event_tx: None,
            next_events: None,
            documents: HashMap::new(),
            doc_metadata: HashMap::new(),
            pending_opens: Vec::new(),
            censuses: Vec::new(),
            census_docs: HashSet::new(),
            census_signals: RefCell::new(Vec::new()),
            pinned_inviters: HashMap::new(),
            account_pins: account_pins::AccountPins::default(),
            murmure_roots: HashSet::new(),
            typed_opens: HashSet::new(),
            pending_pre_session_updates: Vec::new(),
            opening: HashMap::new(),
            session_nonces: HashMap::new(),
            light: HashMap::new(),
            resumed_clocks: HashMap::new(),
            #[cfg(feature = "dev-login")]
            dev_username: None,
        }
    }

    /// Stores the sender half of the internal event queue. Called once by
    /// [`run_wasm`] before the select loop, so JS closures and HTTP tasks can
    /// push events into the main loop without blocking.
    pub(crate) fn set_event_tx(&mut self, tx: ambre_bus::conduit::UnboundedSender<SyncEvent>) {
        self.event_tx = Some(tx);
    }

    pub(super) fn auth_context(&self) -> http::AuthContext {
        http::AuthContext {
            api_base: self.api_base.clone(),
            url_scheme: self.url_scheme,
            tokens: self.tokens.clone(),
            renewing: self.renewing.clone(),
            renewed: self.event_tx.clone(),
            kept: self.kept_link(),
        }
    }

    // -- Outbound: Sync -> Logic ------------------------------------------------

    pub(super) fn send_to_logic(&self, event: LogicEvent) {
        // An open a census runs tells the census alone (`SYNC-312`).
        if let Some((document_id, signal)) = census::subject(&event) {
            if let Some(signal) = signal
                && self.censuses.iter().any(|c| c.awaits(document_id))
            {
                self.census_signals.borrow_mut().push((document_id, signal));
            }
            if self.census_docs.contains(&document_id) {
                return;
            }
        }
        if let Err(refused) = self.logic_tx.send(event) {
            let ev = refused.into_inner();
            crate::log::warning!(
                "Sync: Logic receiver dropped, discarding {:?}",
                std::mem::discriminant(&*ev),
            );
        }
    }

    /// Routes a decrypted inbound payload to the Logic thread, or raises a
    /// non-fatal `SyncWarning` on a decode/decrypt failure (drop semantics).
    /// `opened` is `None` when the document is not open in this session.
    pub(super) fn deliver_remote<T>(
        &self,
        document_id: Id<Document>,
        opened: Option<Result<T, pipeline::PipelineError>>,
        make_event: impl FnOnce(T) -> LogicEvent,
    ) {
        match opened {
            None => {
                crate::log::warning!(
                    "Sync: inbound message for unopened doc {document_id:?}, dropping"
                )
            }
            Some(Ok(payload)) => self.send_to_logic(make_event(payload)),
            Some(Err(e)) => {
                crate::log::warning!("Sync: dropping inbound for {document_id:?}: {e}");
                self.send_to_logic(LogicEvent::SyncWarning {
                    document_id,
                    code: e.warning(),
                });
            }
        }
    }

    // -- Outbound: Sync -> Server (WebSocket) -----------------------------------

    /// Hook the in-memory mock transport onto this SyncState. In test mode the
    /// mock captures every WS message that would be sent, without touching
    /// JS / WASM APIs.
    pub fn set_mock_ws(
        &mut self,
        tx: ambre_bus::conduit::UnboundedSender<Payload<ambre_protocol::WireFrame>>,
    ) {
        self.mock_ws_tx = Some(tx);
    }

    /// Test seam: mark an already-open document as existing server-side, so the
    /// outbound path sends updates directly instead of buffering them behind a
    /// lazy-creation POST. In production this flag is set by the async
    /// `OpenDocumentReady` (server returned members) or `DocumentMaterialized`
    /// flows. Neither can complete in a synchronous native test.
    // Its two callers sign in by a bare name, which only a `dev-login` build
    // holds, and cargo-mutants builds without it, so it skips the seam.
    #[cfg_attr(test, mutants::skip)]
    pub fn mark_document_server_created(&mut self, document_id: Id<Document>) {
        if let Some(doc_state) = self.documents.get_mut(&document_id) {
            doc_state.existence = crate::Existence::OnRelay;
        }
    }

    /// Number of currently-open document sync sessions.
    pub fn documents_len(&self) -> Count<OpenDocuments> {
        Count::of(self.documents.len())
    }

    /// Sends a control frame: a subscription or a catch-up request.
    ///
    /// A frame that carries a payload is refused and dropped here. Only the
    /// seal builds one, and it reaches the socket through [`Self::ws_send_sealed`]
    /// (`SYNC-001`).
    pub(super) fn ws_send(&self, msg: &WsClientMsg) {
        if carries_payload(msg) {
            crate::log::error!("[Sync->Server] a payload frame that skipped the seal, dropped");
            return;
        }
        if let WsClientMsg::RequestMissing {
            document_id,
            after_seq,
        } = msg
            && self.space_replay_ask(*document_id, *after_seq) == websocket::AskSlot::Held
        {
            return;
        }
        self.push_frame(msg);
    }

    /// Sends a frame the seal built (`SYNC-001`).
    pub(super) fn ws_send_sealed(&self, frame: &pipeline::SealedFrame) {
        self.push_frame(frame.message());
    }

    /// Encode and push a client message onto the WebSocket.
    ///
    /// A missing socket or a failed `send` is a transient network condition, not
    /// a programmer error. It must **not** panic: a panic is `panic=abort` and
    /// would tear the Sync thread down silently. Callers already gate on
    /// `self.ws.is_some()`; this only logs if that race is lost. The reconnect
    /// path (onclose -> backoff) re-establishes the socket.
    pub(super) fn push_frame(&self, msg: &WsClientMsg) {
        let wire = encode_client_msg(msg);
        let Some(ws) = self.ws.as_ref() else {
            if let Some(tx) = &self.mock_ws_tx {
                let _ = tx.send(wire);
                return;
            }
            if self.inbound_held == InboundHold::Held
                && matches!(msg, WsClientMsg::Update(_) | WsClientMsg::Routed { .. })
            {
                // A hold is ours, not the network's: keep the edit for the
                // reopen rather than lose it (`SYNC-059`).
                self.held_outbox.borrow_mut().push(wire);
                return;
            }
            crate::log::warning!("[Sync->Server] ws_send called with no socket, dropping message");
            return;
        };
        crate::log::debug!(
            "[Sync->Server] ws_send {:?} -> {} bytes wire",
            std::mem::discriminant(msg),
            wire.len().get()
        );
        self.send_wire(ws, wire);
    }

    /// Sends the frames kept while the socket was held closed, in order, on
    /// whichever transport is up. With none, they stay kept.
    pub(super) fn flush_held_outbox(&self) {
        let held = std::mem::take(&mut *self.held_outbox.borrow_mut());
        for wire in held {
            if let Some(ws) = self.ws.as_ref() {
                self.send_wire(ws, wire);
            } else if let Some(tx) = &self.mock_ws_tx {
                let _ = tx.send(wire);
            } else {
                self.held_outbox.borrow_mut().push(wire);
            }
        }
    }

    /// Pushes one encoded frame onto the socket.
    fn send_wire(&self, ws: &WebSocket, wire: Payload<ambre_protocol::WireFrame>) {
        // `wire` lives in the wasm heap, which is a SharedArrayBuffer under the
        // shared-memory threading model. Browsers reject `WebSocket.send` on a
        // view backed by a SharedArrayBuffer, so copy into a fresh (non-shared)
        // ArrayBuffer first.
        let buf =
            js_sys::Uint8Array::new_with_length(wire.len().saturating_len().to_usize() as u32);
        buf.copy_from(wire.as_bytes());
        if let Err(e) = ws.send_with_array_buffer(&buf.buffer()) {
            crate::log::warning!(
                "[Sync->Server] WebSocket send failed ({e:?}); reconnect will retry"
            );
        }
        if let Some(tx) = &self.mock_ws_tx {
            let _ = tx.send(wire);
        }
    }

    // -- Inbound: Logic -> Sync -------------------------------------------------

    /// Whether a transport (real WebSocket or mock) is available.
    pub(super) fn ws_connected(&self) -> bool {
        self.ws.is_some() || self.mock_ws_tx.is_some()
    }
}
