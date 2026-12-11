use super::*;
use crate::rekey::Refusal;
use ambre_core::{Bounded, RefusalCode};
use ambre_core::{Ms, TimeSpan};

/// The demultiplex of the frames the relay sends on the session socket.
mod inbound;
/// The select loop's reaction to each internal event.
mod react;
/// The replay of a document's missing history: its asks, their spacing and the budget of its stops.
mod replay;
/// The key a rotation hands this client, and a frame the relay refused for a rotation owed.
mod rotated;
pub(crate) use replay::{AskSlot, ReplayAsk, ReplayStops};
#[cfg(test)]
use replay::{REPLAY_RETRY_LIMIT, replay_retry_delay};

/// Whether a socket frame of `len` bytes is read at all, checked before the
/// frame is copied into the worker's memory (`SYNC-277`, audit `W206`). The
/// ceiling is a row of `ambre-spec-budgets.md` section 1. A replay page of
/// the relay is one frame, so the ceiling sits far above one delta.
#[cfg_attr(
    not(any(test, target_arch = "wasm32")),
    expect(dead_code, reason = "only the wasm socket callback reads a frame")
)]
pub(crate) fn frame_fits(len: ambre_core::Count<ambre_core::Octets>) -> bool {
    const FRAME_CEILING: ambre_core::Count<ambre_core::Octets> =
        ambre_core::Count::new(128 * 1024 * 1024);
    len <= FRAME_CEILING
}

impl SyncState {
    /// Sends the access token as the socket's first frame. The relay reads
    /// nothing else until this frame opens the session (`SRV-031`).
    pub(crate) fn authenticate_socket(&mut self) {
        // The frame shares the token's wrapper; no bare copy of it is made.
        let Some(token) = self
            .tokens
            .borrow()
            .as_ref()
            .map(|t| t.access_token().clone())
        else {
            crate::log::warning!("Sync: socket opened before the access token is ready");
            return;
        };
        self.ws_send(&WsClientMsg::Authenticate { token });
    }

    // -- WebSocket lifecycle ---------------------------------------------------

    /// Opens the session-level multiplexed WebSocket. Called after an unlock or
    /// a key setup. If the socket is already present (reconnection), it is
    /// replaced. All open documents are automatically re-subscribed.
    #[cfg(target_arch = "wasm32")]
    // The wasm twin: a host build never compiles it, so cargo-mutants skips it.
    #[cfg_attr(test, mutants::skip)]
    pub(crate) fn open_websocket(&mut self) {
        if self.update_owed == ClientUpdate::Owed || self.inbound_held == InboundHold::Held {
            return;
        }
        // The socket mirrors the REST scheme (`socket_address`). A
        // hardcoded `wss://` fails on a localhost http dev server (TLS error,
        // WS close code 1015).
        if self.tokens.borrow().is_none() {
            crate::log::warning!("Sync: WebSocket open requested before access token is ready");
            return;
        }
        let url = crate::http::Url::<crate::http::Socket>::of(self.url_scheme, &self.api_base);
        match WebSocket::new(url.as_str()) {
            Ok(ws) => {
                ws.set_binary_type(web_sys::BinaryType::Arraybuffer);
                self.wire_ws_callbacks(&ws);
                self.ws = Some(ws);
                // The token and the subscriptions are sent from the `onopen`
                // handler, NOT here. The socket is still CONNECTING at this point
                // and `ws_send` would be dropped. The server would then hold a
                // socket that never authenticates, and close it.
                crate::log::info!("Sync: WebSocket connecting ({url})");
            }
            Err(e) => {
                crate::log::error!("Sync: WebSocket::new({url}) failed: {e:?}");
            }
        }
    }

    /// Native / host-test stub: does nothing (mock transport handles WS).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn open_websocket(&mut self) {
        if self.update_owed == ClientUpdate::Owed || self.inbound_held == InboundHold::Held {
            return;
        }
        self.socket_opens = self.socket_opens.incremented();
        crate::log::info!("Sync: WebSocket opened (native mock)");
    }

    /// (Re)subscribes every server-side document once the socket is OPEN, and
    /// pulls anything missed while disconnected. Called from the `onopen` handler
    /// so it works identically for the first connection and every reconnect
    /// (after a network drop or a silent reauth). Local-only documents are not
    /// subscribed here -- they subscribe after lazy creation materializes them.
    pub(crate) fn resubscribe_all(&mut self) {
        // Each replay below starts afresh, so its stops count from zero
        // (`SYNC-154`). The relay's window counts per socket (`SYNC-188`).
        self.replay_stops.clear();
        self.replay_asks.borrow_mut().clear();
        for (doc_id, last_seq) in self
            .documents
            .iter()
            .filter(|(_, d)| d.existence == crate::Existence::OnRelay)
            .map(|(id, d)| (*id, d.last_seq))
            .collect::<Vec<_>>()
        {
            self.ws_send(&WsClientMsg::Subscribe {
                document_id: doc_id,
            });
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id: doc_id,
                after_seq: last_seq,
            });
        }
        // An evicted document still counts what it missed (`RESID-014`).
        for (document_id, seen) in self.light_cursors() {
            self.ws_send(&WsClientMsg::Subscribe { document_id });
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id,
                after_seq: seen,
            });
        }
        // A channel watched from the head has no cursor to replay from yet.
        for document_id in self.light_heads() {
            self.ws_send(&WsClientMsg::Subscribe { document_id });
        }
    }

    /// Attaches onmessage / onclose / onerror closures to `ws`. Each closure
    /// pushes the decoded event into `self.event_tx`, so the non-blocking select
    /// loop in [`run_wasm`] processes them without blocking the JS event loop.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn wire_ws_callbacks(&mut self, ws: &WebSocket) {
        let event_tx = self.event_tx.clone();

        if let Some(tx) = event_tx.clone() {
            let onmessage = Closure::wrap(Box::new(move |e: JsValue| {
                let msg: MessageEvent = match e.dyn_into() {
                    Ok(m) => m,
                    Err(_) => return,
                };
                let data = msg.data();
                let array_buf: js_sys::ArrayBuffer = match data.dyn_into() {
                    Ok(a) => a,
                    Err(_) => return,
                };
                // The copy into the worker's memory comes after the check:
                // that memory never shrinks (`SYNC-277`, audit `W206`).
                let len = ambre_core::Count::<ambre_core::Octets>::new(u64::from(
                    array_buf.byte_length(),
                ));
                if !frame_fits(len) {
                    crate::log::error!(
                        "Sync: a socket frame of {} bytes passes its ceiling",
                        len.get()
                    );
                    return;
                }
                let frame = ambre_core::Payload::<WireFrame>::new(
                    js_sys::Uint8Array::new(&array_buf).to_vec(),
                );
                match decode_server_msg(&frame) {
                    Ok(server_msg) => {
                        let _ = tx.send(SyncEvent::WsMessage(server_msg));
                    }
                    Err(e) if e.is_from_newer_peer() => {
                        let _ = tx.send(SyncEvent::WireOutdated);
                    }
                    Err(e) => crate::log::error!("Sync: WS decode error: {e:?}"),
                }
            }) as Box<dyn FnMut(JsValue)>);
            ws.set_onmessage(Some(onmessage.as_ref().unchecked_ref()));
            self._onmessage = Some(onmessage);
        }

        if let Some(tx) = event_tx.clone() {
            let onclose = Closure::wrap(Box::new(move |e: JsValue| {
                let ce: CloseEvent = match e.dyn_into() {
                    Ok(c) => c,
                    Err(_) => return,
                };
                let _ = tx.send(SyncEvent::WsDisconnected {
                    code: Bounded::<CloseCode>::new(ce.code()),
                    reason: ce.reason(),
                });
            }) as Box<dyn FnMut(JsValue)>);
            ws.set_onclose(Some(onclose.as_ref().unchecked_ref()));
            self._onclose = Some(onclose);
        }

        if let Some(tx) = event_tx.clone() {
            let onerror = Closure::wrap(Box::new(move |_e: JsValue| {
                let _ = tx.send(SyncEvent::WsError);
            }) as Box<dyn FnMut(JsValue)>);
            ws.set_onerror(Some(onerror.as_ref().unchecked_ref()));
            self._onerror = Some(onerror);
        }

        if let Some(tx) = event_tx {
            let onopen = Closure::wrap(Box::new(move |_e: JsValue| {
                let _ = tx.send(SyncEvent::WsOpened);
            }) as Box<dyn FnMut(JsValue)>);
            ws.set_onopen(Some(onopen.as_ref().unchecked_ref()));
            self._onopen = Some(onopen);
        }
    }

    /// Arms the reconnect backoff after a failed attempt, so a rejected
    /// upgrade does not trigger a tight reconnect storm.
    pub(crate) fn schedule_reconnect(&mut self) {
        let next = self.lifecycle.back_off((self.clock)(), Self::jitter());
        self.follow(next);
    }

    /// Carries out what the socket lifecycle decided.
    fn follow(&mut self, next: lifecycle::Next) {
        match next {
            lifecycle::Next::Idle => {}
            lifecycle::Next::Open => {
                // Only when still wanted and not already reopened. A timer
                // armed before a setup refusal must not retry it.
                if self.ws.is_none()
                    && !self.documents.is_empty()
                    && self.setup_owed == KeySetupDebt::Settled
                {
                    self.open_websocket();
                }
            }
            lifecycle::Next::Renew => self.reauthenticate(),
            lifecycle::Next::Wait { delay } => self.arm_reconnect_timer(delay),
            lifecycle::Next::SetupOwed => {
                // The socket reopens once a session with keys is stored
                // (`SYNC-133`). Meanwhile the client is told a setup is owed
                // (`SYNC-134`).
                self.setup_owed = KeySetupDebt::Owed;
                self.send_to_logic(LogicEvent::SetupRequired);
            }
        }
    }

    /// The fraction of a reconnect delay added to it, so clients cut off
    /// together do not all return together.
    #[cfg(target_arch = "wasm32")]
    // The wasm twin: a host build never compiles it, so cargo-mutants skips it.
    #[cfg_attr(test, mutants::skip)]
    fn jitter() -> f64 {
        js_sys::Math::random()
    }

    /// Native: no jitter, so a host test reads the exact delays.
    #[cfg(not(target_arch = "wasm32"))]
    fn jitter() -> f64 {
        0.0
    }

    /// Asks the worker's timers for a [`SyncEvent::ReconnectNow`] in
    /// `delay`. The shell only schedules: the lifecycle decides what the
    /// timer means when it fires.
    #[cfg(target_arch = "wasm32")]
    fn arm_reconnect_timer(&mut self, delay: TimeSpan<Ms>) {
        use wasm_bindgen::JsCast;

        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        let cb = Closure::wrap(Box::new(move || {
            let _ = tx.send(SyncEvent::ReconnectNow);
        }) as Box<dyn FnMut()>);
        if let Ok(scope) = js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() {
            let _ = scope.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.as_ref().unchecked_ref(),
                i32::try_from(delay.get()).unwrap_or(i32::MAX),
            );
            crate::log::warning!("Sync: reconnect scheduled in {}ms", delay.get());
        }
        // Keep the closure alive until it fires (replaces any previous pending one).
        self._reconnect_timer = Some(cb);
    }

    /// Native: no timer. A host test advances the clock and sends
    /// [`SyncEvent::ReconnectNow`] itself.
    #[cfg(not(target_arch = "wasm32"))]
    fn arm_reconnect_timer(&mut self, _delay: TimeSpan<Ms>) {}

    /// Asks the worker's timers for `event` in `delay`, such as a
    /// [`SyncEvent::ReplayRetry`]. The closure runs once and frees itself, so
    /// several documents can wait at once.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn arm_event_timer(&self, event: SyncEvent, delay: TimeSpan<Ms>) {
        use wasm_bindgen::JsCast;

        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        let cb = Closure::once_into_js(move || {
            let _ = tx.send(event);
        });
        if let Ok(scope) = js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() {
            let _ = scope.set_timeout_with_callback_and_timeout_and_arguments_0(
                cb.unchecked_ref(),
                i32::try_from(delay.get()).unwrap_or(i32::MAX),
            );
        }
    }

    /// Native: no timer. A host test sends the event itself.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn arm_event_timer(&self, _event: SyncEvent, _delay: TimeSpan<Ms>) {}

    /// Silently renews the access token after a WS auth rejection (close
    /// [`ambre_protocol::ws::RelayClose::UNAUTHORIZED`]) and signals the
    /// outcome via [`SyncEvent::Reauthenticated`]. Runs the refresh off the
    /// select loop so it does not block; the shared token store is updated in
    /// place on success.
    #[cfg(target_arch = "wasm32")]
    // The wasm twin: a host build never compiles it, so cargo-mutants skips it.
    #[cfg_attr(test, mutants::skip)]
    pub(crate) fn reauthenticate(&mut self) {
        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        let auth = self.auth_context();
        let stale = self
            .tokens
            .borrow()
            .as_ref()
            .map(|t| t.access_token().clone());
        crate::spawn(async move {
            let renewed = match stale {
                Some(stale) => auth.renew(&stale).await,
                None => Err(crate::http::HttpError::Local(
                    ambre_core::LocalFailure::NotSignedIn,
                )),
            };
            let outcome = match renewed {
                Ok(()) => Reauth::Renewed,
                Err(e) => {
                    crate::log::warning!("Sync: token refresh failed: {e}");
                    Reauth::Failed
                }
            };
            let _ = tx.send(SyncEvent::Reauthenticated { outcome });
        });
    }

    /// Native / host-test stub: no token refresh, just reconnect.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn reauthenticate(&mut self) {
        self.open_websocket();
    }

    /// Closes the socket with its handlers detached, so its close schedules
    /// no reconnect, then reports every document disconnected.
    fn close_quietly(&mut self, reason: &str) {
        if let Some(ws) = self.ws.take() {
            ws.set_onmessage(None);
            ws.set_onclose(None);
            ws.set_onerror(None);
            let _ = ws.close();
        }
        self.handle_ws_disconnected(None, reason.to_owned());
    }

    /// Stops reading the relay while the path back to the Logic thread is
    /// full (`SYNC-059`). A browser socket cannot pause, so it is closed. The
    /// relay keeps every delta, and the reopen asks for what was missed.
    pub(crate) fn hold_inbound(&mut self) {
        if self.inbound_held == InboundHold::Held {
            return;
        }
        self.inbound_held = InboundHold::Held;
        self.close_quietly("inbound held");
    }

    /// Reopens the socket once the path back has room. The open resubscribes
    /// every document from its last sequence, then sends what was kept.
    pub(crate) fn release_inbound(&mut self) {
        if self.inbound_held == InboundHold::Released {
            return;
        }
        self.inbound_held = InboundHold::Released;
        if self.ws.is_none()
            && !self.documents.is_empty()
            && self.setup_owed == KeySetupDebt::Settled
        {
            self.lifecycle.reset();
            self.open_websocket();
        }
    }

    /// Called by the select loop on a `WsDisconnected` event. Clears the socket
    /// and notifies the Logic thread that every open document lost its
    /// connection. A reconnection is attempted immediately.
    pub(crate) fn handle_ws_disconnected(
        &mut self,
        code: Option<Bounded<CloseCode>>,
        reason: String,
    ) {
        crate::log::warning!("Sync: WS disconnected (code={code:?}): {reason}");
        self.ws = None;
        self._onmessage = None;
        self._onclose = None;
        self._onerror = None;
        for doc_id in self.documents.keys().copied().collect::<Vec<_>>() {
            self.send_to_logic(LogicEvent::ConnectionStatus {
                document_id: doc_id,
                connected: ambre_core::LinkState::Disconnected,
            });
        }
        self.report_relay_link(ambre_core::LinkState::Disconnected);
    }

    /// Reports the link of the socket apart from any document, once per
    /// change (`SYNC-337`). The home opens no document, so the link of a
    /// document cannot tell it whether the relay answers.
    fn report_relay_link(&mut self, link: ambre_core::LinkState) {
        if self.relay_link == Some(link) {
            return;
        }
        self.relay_link = Some(link);
        self.send_to_logic(LogicEvent::RelayLink { connected: link });
    }

    /// Hands a close with `code`, or an error with none, to the lifecycle,
    /// then carries out what it decided.
    fn socket_closed(&mut self, code: Option<Bounded<CloseCode>>) {
        let demand = if self.documents.is_empty() {
            crate::lifecycle::Demand::Unneeded
        } else {
            crate::lifecycle::Demand::Needed
        };
        let next = self
            .lifecycle
            .closed(code, demand, (self.clock)(), Self::jitter());
        self.follow(next);
    }

    /// Processes one [`SyncEvent`] received from the internal event queue.
    /// Dispatches WebSocket frames to the existing [`handle_ws_message`]
    /// pipeline, applies state mutations from HTTP result events, and handles
    /// disconnection / errors.
    /// Hold the keys a setup just stored, and the pair the relay bound to
    /// them, then open the socket the setup owed (`SYNC-133`).
    fn adopt_new_keys(
        &mut self,
        master_seed: MasterSeed,
        signing_key: SigningKey,
        exchange_key: StaticSecret,
        tokens: http::TokenPair,
    ) {
        self.master_seed = Some(master_seed);
        self.signing_key = Some(signing_key);
        self.exchange_key = Some(exchange_key);
        self.hold_tokens(tokens);
        self.setup_owed = KeySetupDebt::Settled;
        self.open_websocket();
        self.flush_pending_opens();
    }

    // -- Inbound: Server -> Sync (WebSocket demux) -----------------------------
}

#[cfg(test)]
mod tests {
    use super::{REPLAY_RETRY_LIMIT, frame_fits, replay_retry_delay};
    use crate::http::{AccessToken, Credential, TokenPair};
    use crate::{
        InboundHold, InitialReplay, LogicEvent, LogicSink, SyncDocumentState, SyncEvent, SyncState,
    };
    use ambre_bus::DocType;
    use ambre_core::id::{Document, Id, User};
    use ambre_core::{Bounded, RefusalCode, Relay, Seq};
    use ambre_core::{Instant, UnixMs};
    use ambre_crypto::{DocumentKey, MasterSeed};
    use ambre_protocol::ws::{CloseCode, RelayClose};
    use ambre_protocol::ws::{WsClientMsg, WsServerMsg, decode_client_msg};

    /// `SYNC-277`, audit `W206`: a frame up to its ceiling is read, and one
    /// past it is not copied at all.
    #[test]
    fn a_socket_frame_past_its_ceiling_is_not_read() {
        let mib = |n: u64| ambre_core::Count::<ambre_core::Octets>::new(n * 1024 * 1024);
        assert!(frame_fits(mib(4)));
        assert!(frame_fits(mib(128)));
        assert!(!frame_fits(mib(128).plus(ambre_core::Count::new(1))));
    }

    /// A worker holding one open document, and the queue of what it tells Logic.
    fn with_open_document() -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
        let (sink, rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let id = Id::<Document>::mint();
        state.documents.insert(
            id,
            SyncDocumentState::new(
                id,
                DocumentKey::generate(),
                DocType::Prose,
                crate::Existence::LocalOnly,
            ),
        );
        (state, rx)
    }

    fn closed(code: Option<Bounded<CloseCode>>) -> SyncEvent {
        SyncEvent::WsDisconnected {
            code,
            reason: String::new(),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// `SYNC-064`, `SYNC-098`: the worker walks its lifecycle on its own
    /// clock. A dropped socket waits out the backoff before it reopens, and a
    /// timer that fires early opens nothing. A refusal before any frame
    /// doubles the wait, and a frame resets it.
    #[test]
    fn a_dropped_socket_reopens_on_the_clock_and_a_frame_resets_the_wait() {
        let (mut state, _rx) = with_open_document();
        let now = std::rc::Rc::new(std::cell::Cell::new(0_u64));
        let clock = now.clone();
        state.clock = std::rc::Rc::new(move || Instant::<UnixMs>::new(clock.get()));
        let fire_at = |state: &mut SyncState, at: u64| {
            now.set(at);
            state.handle_sync_event(SyncEvent::ReconnectNow);
            state.socket_opens.get()
        };

        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        assert_eq!(fire_at(&mut state, 249), 0, "early: nothing reopens");
        assert_eq!(fire_at(&mut state, 250), 1);

        // Opened, then refused before any frame: the wait doubles.
        state.handle_sync_event(SyncEvent::WsOpened);
        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        assert_eq!(fire_at(&mut state, 749), 1);
        assert_eq!(fire_at(&mut state, 750), 2);

        // A frame proves the session live, so the next wait is the first.
        let document_id = *state.documents.keys().next().expect("one document");
        state.handle_ws_message(ambre_protocol::ws::WsServerMsg::Subscribed { document_id });
        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        assert_eq!(fire_at(&mut state, 999), 2);
        assert_eq!(fire_at(&mut state, 1000), 3);
        assert_eq!(fire_at(&mut state, 5000), 3, "one open per deadline");
    }

    /// `SYNC-059`: while the inbound path holds the socket closed, only an
    /// edit is kept for the reopen. Any other frame is dropped: the reopen
    /// subscribes again on its own.
    #[test]
    fn while_held_only_an_edit_is_kept_for_the_reopen() {
        let (mut state, _rx) = with_open_document();
        state.inbound_held = InboundHold::Held;
        let document_id = *state.documents.keys().next().expect("one document");
        state.push_frame(&WsClientMsg::Subscribe { document_id });
        assert!(state.held_outbox.borrow().is_empty());
    }

    /// `SYNC-045`: a presence sample from a member opens under the key it
    /// names. It reaches Logic as the bytes its author sealed, under the
    /// member its signing key resolves to.
    #[test]
    fn a_remote_ephemeral_reaches_logic_as_its_author_sealed_it() {
        let (sink, rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let document_id = Id::<Document>::mint();
        let doc_key = DocumentKey::from_array([0x11; 32]);
        let signing = MasterSeed::from_array([0x22; 32]).derive_signing_key();
        let author = ambre_core::FixedBytes::from_array(signing.verifying_key().to_bytes());
        let alice = Id::<User>::mint();
        let mut doc_state = SyncDocumentState::new(
            document_id,
            doc_key.clone(),
            DocType::Prose,
            crate::Existence::LocalOnly,
        );
        doc_state.set_signing_keys([(author, alice)]);
        state.documents.insert(document_id, doc_state);
        let public_data = ambre_protocol::EphemeralPublicData {
            document_id,
            pub_key: author,
            key_id: doc_key.id(),
            counter: Seq::<ambre_protocol::messages::Ephemerals>::new(1),
            log_head: ambre_protocol::LogHead::EMPTY,
            log_entry: None,
        };
        let session = ambre_core::FixedBytes::from_array([5; 16]);
        let eph = crate::pipeline::seal_ephemeral(
            &crate::pipeline::presence_body(
                &session,
                &ambre_core::Payload::new(b"cursor@42".to_vec()),
            ),
            public_data,
            &doc_key,
            &signing,
        )
        .expect("seal");
        state.handle_ws_message(WsServerMsg::Ephemeral(eph));
        let delivered = std::iter::from_fn(|| rx.try_recv().ok()).find_map(|event| match event {
            LogicEvent::RemoteEphemeral {
                from_user_id,
                payload,
                ..
            } => Some((from_user_id, payload)),
            _ => None,
        });
        let Some((from, payload)) = delivered else {
            panic!("the sample reaches Logic");
        };
        assert_eq!(from, alice);
        assert_eq!(payload.as_bytes(), b"cursor@42");
    }

    /// `SYNC-216`: a sample whose signature fails moves no replay counter.
    /// The relay forges one under Alice's key at the highest counter, and
    /// her genuine sample at counter 2 still reaches Logic.
    #[test]
    fn a_forged_sample_moves_no_replay_counter() {
        let (sink, rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let document_id = Id::<Document>::mint();
        let doc_key = DocumentKey::from_array([0x11; 32]);
        let signing = MasterSeed::from_array([0x22; 32]).derive_signing_key();
        let forger = MasterSeed::from_array([0x33; 32]).derive_signing_key();
        let author = ambre_core::FixedBytes::from_array(signing.verifying_key().to_bytes());
        let mut doc_state = SyncDocumentState::new(
            document_id,
            doc_key.clone(),
            DocType::Prose,
            crate::Existence::LocalOnly,
        );
        doc_state.set_signing_keys([(author, Id::<User>::mint())]);
        state.documents.insert(document_id, doc_state);
        let sample = |counter: u64, by: &ed25519_dalek::SigningKey| {
            let public_data = ambre_protocol::EphemeralPublicData {
                document_id,
                pub_key: author,
                key_id: doc_key.id(),
                counter: Seq::<ambre_protocol::messages::Ephemerals>::new(counter),
                log_head: ambre_protocol::LogHead::EMPTY,
                log_entry: None,
            };
            crate::pipeline::seal_ephemeral(
                &crate::pipeline::presence_body(
                    &ambre_core::FixedBytes::from_array([5; 16]),
                    &ambre_core::Payload::new(b"cursor".to_vec()),
                ),
                public_data,
                &doc_key,
                by,
            )
            .expect("seal")
        };
        state.handle_ws_message(WsServerMsg::Ephemeral(sample(u64::MAX, &forger)));
        state.handle_ws_message(WsServerMsg::Ephemeral(sample(2, &signing)));
        let delivered = std::iter::from_fn(|| rx.try_recv().ok())
            .filter(|event| matches!(event, LogicEvent::RemoteEphemeral { .. }))
            .count();
        assert_eq!(delivered, 1, "the genuine sample reaches Logic");
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// `SYNC-066`: a sign-out closes the socket and clears every key. A drop
    /// reported after it reopens nothing, where the same drop before it does.
    #[test]
    fn a_sign_out_closes_the_socket_and_clears_every_key() {
        // A drop, then the reconnect timer once the backoff has passed.
        let reopens = |state: &mut SyncState| {
            let now = std::rc::Rc::new(std::cell::Cell::new(0_u64));
            let clock = now.clone();
            state.clock = std::rc::Rc::new(move || Instant::<UnixMs>::new(clock.get()));
            state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
            now.set(60_000);
            state.handle_sync_event(SyncEvent::ReconnectNow);
            state.socket_opens.get()
        };
        let (mut control, _rx) = with_open_document();
        assert_eq!(reopens(&mut control), 1, "control: a drop reopens");

        let (mut state, rx) = with_open_document();
        let master_seed = MasterSeed::from_array([7u8; 32]);
        state.signing_key = Some(master_seed.derive_signing_key());
        state.exchange_key = Some(master_seed.derive_exchange_key());
        state.master_seed = Some(master_seed);
        let id = *state.documents.keys().next().expect("one document");
        state
            .session_nonces
            .insert(id, ambre_core::FixedBytes::from_array([1; 16]));
        *state.tokens.borrow_mut() = Some(TokenPair::new(
            Credential::new("access".to_owned()),
            Credential::new("refresh".to_owned()),
            ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
        ));
        let (tx, wire) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(tx);

        state.handle_logout();
        assert!(wire.is_disconnected(), "the socket is closed");
        assert!(state.master_seed.is_none());
        assert!(state.signing_key.is_none());
        assert!(state.exchange_key.is_none());
        assert!(state.tokens.borrow().is_none());
        assert!(state.documents.is_empty());
        assert!(state.session_nonces.is_empty());

        assert_eq!(reopens(&mut state), 0, "nothing reopens");
        assert!(rx.try_iter().next().is_none(), "nothing reaches Logic");
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// A socket refused for a key setup still owed is neither renewed nor
    /// retried, by a timer armed before or a renewal landing after (`SYNC-133`).
    /// Once a session with keys is stored, it reopens.
    #[test]
    fn a_socket_refused_for_a_setup_owed_is_neither_renewed_nor_retried() {
        // Control: the authentication code does reopen, so a count of zero
        // below is the refusal's doing and not the harness's.
        let (mut renewed, _rx) = with_open_document();
        renewed.handle_sync_event(closed(Some(Bounded::<CloseCode>::UNAUTHORIZED)));
        assert_eq!(renewed.socket_opens.get(), 1);

        let (mut state, _rx) = with_open_document();
        state.handle_sync_event(closed(Some(Bounded::<CloseCode>::SETUP_REQUIRED)));
        state.handle_sync_event(SyncEvent::ReconnectNow);
        state.handle_sync_event(SyncEvent::Reauthenticated {
            outcome: crate::Reauth::Renewed,
        });
        assert_eq!(state.socket_opens.get(), 0);

        let master_seed = MasterSeed::from_array([7u8; 32]);
        state.handle_sync_event(SyncEvent::KeysSetUp {
            id: ambre_bus::next_request(),
            recovery_words: ambre_bus::Confidential::<ambre_bus::RecoveryWords>::default(),
            signing_key: master_seed.derive_signing_key(),
            exchange_key: master_seed.derive_exchange_key(),
            master_seed,
            tokens: TokenPair::new(
                Credential::new("access".to_owned()),
                Credential::new("refresh".to_owned()),
                ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
            ),
            user_id: Id::<User>::mint(),
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
            email: "ada@example.org".into(),
            address: ambre_core::AddressStanding::Held,
        });
        assert_eq!(state.socket_opens.get(), 1);
    }

    /// A socket refused for a key setup still owed reaches Logic as a setup to
    /// complete, and as nothing else (`SYNC-134`).
    #[test]
    fn a_socket_refused_for_a_setup_owed_reaches_logic_as_a_setup() {
        let (mut state, rx) = with_open_document();
        state.handle_sync_event(closed(Some(Bounded::<CloseCode>::SETUP_REQUIRED)));
        let told: Vec<LogicEvent> = rx.try_iter().collect();
        assert!(told.iter().any(|e| matches!(e, LogicEvent::SetupRequired)));
        assert!(!told.iter().any(|e| matches!(
            e,
            LogicEvent::ApiError { .. } | LogicEvent::AuthError { .. }
        )));
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// A frame of a newer wire version reaches Logic once as an update to
    /// install, never as an error (`SYNC-137`). No timer or renewal reopens
    /// the socket.
    #[test]
    fn a_newer_wire_version_reaches_logic_as_an_update_and_closes_for_good() {
        let (mut state, rx) = with_open_document();
        state.handle_sync_event(SyncEvent::WireOutdated);
        state.handle_sync_event(SyncEvent::WireOutdated);
        state.handle_sync_event(closed(Some(Bounded::<CloseCode>::UNAUTHORIZED)));
        state.handle_sync_event(SyncEvent::ReconnectNow);
        state.handle_sync_event(SyncEvent::Reauthenticated {
            outcome: crate::Reauth::Renewed,
        });
        assert_eq!(state.socket_opens.get(), 0);
        let told: Vec<LogicEvent> = rx.try_iter().collect();
        let updates = told
            .iter()
            .filter(|e| matches!(e, LogicEvent::UpdateRequired))
            .count();
        assert_eq!(updates, 1);
        assert!(!told.iter().any(|e| matches!(
            e,
            LogicEvent::ApiError { .. } | LogicEvent::AuthError { .. }
        )));
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// A hold stops reading the relay until the release, and nothing else
    /// reopens the socket meanwhile (`SYNC-059`). The reopen asks for what was
    /// missed, then sends the edit sealed during the hold.
    #[test]
    fn a_held_inbound_reopens_only_on_release_and_catches_up() {
        use ambre_bus::SyncCommand;
        use ambre_protocol::messages::{Relay, Seq};
        use ambre_protocol::ws::{WsClientMsg, decode_client_msg};

        let (sink, _rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        state.signing_key = Some(MasterSeed::generate().derive_signing_key());
        let id = Id::<Document>::mint();
        let mut doc = SyncDocumentState::new(
            id,
            DocumentKey::generate(),
            DocType::Prose,
            crate::Existence::OnRelay,
        );
        doc.last_seq = Seq::<Relay>::new(7);
        state.documents.insert(id, doc);
        state
            .session_nonces
            .insert(id, ambre_core::FixedBytes::from_array([1; 16]));

        state.handle_command(SyncCommand::HoldInbound);
        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        state.handle_sync_event(SyncEvent::ReconnectNow);
        state.handle_sync_event(SyncEvent::Reauthenticated {
            outcome: crate::Reauth::Renewed,
        });
        assert_eq!(state.socket_opens.get(), 0, "held: nothing reopens");
        state.handle_command(SyncCommand::SendUpdate {
            document_id: id,
            payload: b"typed during the hold".to_vec().into(),
            summary: None,
        });
        assert_eq!(state.held_outbox.borrow().len(), 1, "the edit is kept");

        let (tx, wire) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(tx);
        state.handle_command(SyncCommand::ReleaseInbound);
        assert_eq!(state.socket_opens.get(), 1);
        state.handle_sync_event(SyncEvent::WsOpened);
        let sent: Vec<WsClientMsg> = wire
            .try_iter()
            .map(|bytes| decode_client_msg(&bytes).expect("decode"))
            .collect();
        assert!(matches!(sent[0], WsClientMsg::Subscribe { document_id } if document_id == id));
        assert!(matches!(
            sent[1],
            WsClientMsg::RequestMissing {
                after_seq,
                ..
            } if after_seq.get() == 7
        ));
        assert!(matches!(sent[2], WsClientMsg::Update(_)));
        assert_eq!(sent.len(), 3);
    }

    /// A reopened socket subscribes again to every document the relay holds
    /// (`SYNC-033`), and asks each for what it missed past its own cursor
    /// (`SYNC-086`). A document the relay never created gets neither.
    #[test]
    fn a_reconnect_resubscribes_and_pulls_every_relay_document() {
        use ambre_protocol::messages::{Relay, Seq};
        use ambre_protocol::ws::{WsClientMsg, decode_client_msg};

        let (sink, _rx) = LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let mut cursors = std::collections::HashMap::new();
        for last in [7, 12] {
            let id = Id::<Document>::mint();
            let mut doc = SyncDocumentState::new(
                id,
                DocumentKey::generate(),
                DocType::Trame,
                crate::Existence::OnRelay,
            );
            doc.last_seq = Seq::<Relay>::new(last);
            state.documents.insert(id, doc);
            cursors.insert(id, Seq::<Relay>::new(last));
        }
        let local = Id::<Document>::mint();
        state.documents.insert(
            local,
            SyncDocumentState::new(
                local,
                DocumentKey::generate(),
                DocType::Trame,
                crate::Existence::LocalOnly,
            ),
        );

        let (tx, wire) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(tx);
        state.handle_sync_event(SyncEvent::WsOpened);
        let sent: Vec<WsClientMsg> = wire
            .try_iter()
            .filter_map(|bytes| decode_client_msg(&bytes).ok())
            .collect();

        let subscribed: std::collections::HashSet<Id<Document>> = sent
            .iter()
            .filter_map(|m| match m {
                WsClientMsg::Subscribe { document_id } => Some(*document_id),
                _ => None,
            })
            .collect();
        let pulled: std::collections::HashMap<Id<Document>, Seq<Relay>> = sent
            .iter()
            .filter_map(|m| match m {
                WsClientMsg::RequestMissing {
                    document_id,
                    after_seq,
                } => Some((*document_id, *after_seq)),
                _ => None,
            })
            .collect();
        assert_eq!(subscribed, cursors.keys().copied().collect());
        assert_eq!(pulled, cursors);
        assert_eq!(
            sent.len(),
            4,
            "one subscription and one pull each: {sent:?}"
        );
    }

    /// The socket address carries no query, so no log line, proxy record or
    /// URL holds a token (`SYNC-061`, `SRV-031`).
    #[test]
    fn the_socket_address_carries_no_token() {
        assert_eq!(
            crate::http::Url::<crate::http::Socket>::of(
                crate::http::UrlScheme::Https,
                &crate::http::Url::<crate::http::RelayHost>::new("relay.example".to_owned())
            )
            .as_str(),
            "wss://relay.example/api/ws"
        );
    }

    /// An opened socket sends its token as its first frame, before any
    /// subscription (`SRV-031`). The frame prints no byte of the token.
    #[test]
    fn an_opened_socket_authenticates_before_it_subscribes() {
        use ambre_protocol::ws::{WsClientMsg, decode_client_msg};

        let (mut state, _rx) = with_open_document();
        let id = *state.documents.keys().next().unwrap();
        state.documents.get_mut(&id).unwrap().existence = crate::Existence::OnRelay;
        *state.tokens.borrow_mut() = Some(TokenPair::new(
            Credential::new("acc-s3cr3t".to_owned()),
            Credential::new("ref-s3cr3t".to_owned()),
            ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
        ));
        let (tx, wire) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(tx);
        state.handle_sync_event(SyncEvent::WsOpened);
        let sent: Vec<WsClientMsg> = wire
            .try_iter()
            .map(|bytes| decode_client_msg(&bytes).expect("decode"))
            .collect();
        let WsClientMsg::Authenticate { token } = &sent[0] else {
            panic!("the first frame is {:?}", sent[0]);
        };
        assert_eq!(token.secret().expose(), "acc-s3cr3t");
        assert!(!format!("{:?}", sent[0]).contains("s3cr3t"));
        assert!(matches!(sent[1], WsClientMsg::Subscribe { document_id } if document_id == id));
    }

    /// A token pair logged by `Debug` prints neither token (`SYNC-061`).
    #[test]
    fn a_logged_token_pair_carries_no_token() {
        let pair = TokenPair::new(
            Credential::new("acc-s3cr3t".to_owned()),
            Credential::new("ref-s3cr3t".to_owned()),
            ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
        );
        let shown = format!("{pair:?}");
        assert!(!shown.contains("s3cr3t"), "{shown}");
    }

    /// Both tokens wipe their bytes when dropped (`SYNC-100`): each holds an
    /// `ambre_core::Secret`, and the bound fails the build the day the
    /// wrapper stops wiping.
    #[test]
    fn session_tokens_wipe_on_drop() {
        fn wipes_on_drop<T: zeroize::ZeroizeOnDrop>(_: &T) {}
        let token = Credential::<AccessToken>::new("acc-s3cr3t".to_owned());
        wipes_on_drop(token.secret());
    }

    /// A worker holding one relay document at seq 7, and its socket's wire.
    fn with_relay_document() -> (
        SyncState,
        ambre_bus::conduit::Receiver<LogicEvent>,
        ambre_bus::conduit::Receiver<ambre_core::Payload<ambre_protocol::WireFrame>>,
        Id<Document>,
    ) {
        let (mut state, rx) = with_open_document();
        let id = *state.documents.keys().next().unwrap();
        let doc = state.documents.get_mut(&id).unwrap();
        doc.existence = crate::Existence::OnRelay;
        doc.last_seq = Seq::<Relay>::new(7);
        let (tx, wire) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(tx);
        (state, rx, wire, id)
    }

    fn stopped(document_id: Id<Document>) -> SyncEvent {
        stopped_after(document_id, 3)
    }

    fn stopped_after(document_id: Id<Document>, after: u64) -> SyncEvent {
        SyncEvent::WsMessage(WsServerMsg::ReplayStopped {
            document_id,
            after_seq: Seq::<Relay>::new(after),
        })
    }

    fn retry(
        document_id: Id<Document>,
        ticket: ambre_core::Seq<crate::generation::ReplayTicket>,
    ) -> SyncEvent {
        SyncEvent::ReplayRetry {
            document_id,
            ticket,
        }
    }

    /// The ticket of the timer armed for the latest stop of `id`.
    fn armed(
        state: &SyncState,
        id: Id<Document>,
    ) -> ambre_core::Seq<crate::generation::ReplayTicket> {
        state.replay_stops[&id].ticket
    }

    /// The stops counted against the budget of `id`.
    fn counted(state: &SyncState, id: Id<Document>) -> u32 {
        state.replay_stops[&id].count.get()
    }

    fn sent(
        wire: &ambre_bus::conduit::Receiver<ambre_core::Payload<ambre_protocol::WireFrame>>,
    ) -> Vec<WsClientMsg> {
        wire.try_iter()
            .map(|bytes| decode_client_msg(&bytes).expect("decode"))
            .collect()
    }

    /// `SYNC-188`: the relay answers nothing to a second replay ask of one
    /// document inside its throttle window. So a second ask is held, and
    /// leaves once the window passed, with the lowest cursor held. A timer
    /// that fires early holds it again, a document let go asks nothing, and
    /// a reopened socket asks at once.
    #[test]
    fn a_replay_ask_inside_the_relay_window_waits_for_it_to_pass() {
        let (mut state, _rx, wire, id) = with_relay_document();
        let clock = std::rc::Rc::new(std::cell::Cell::new(1_000_000_u64));
        let now = std::rc::Rc::clone(&clock);
        state.clock = std::rc::Rc::new(move || Instant::<UnixMs>::new(now.get()));
        let ask = |after: u64| WsClientMsg::RequestMissing {
            document_id: id,
            after_seq: Seq::<Relay>::new(after),
        };
        let asked = || -> Vec<u64> {
            sent(&wire)
                .into_iter()
                .filter_map(|m| match m {
                    WsClientMsg::RequestMissing { after_seq, .. } => Some(after_seq.get()),
                    _ => None,
                })
                .collect()
        };
        let pass = |ms: u64| clock.set(clock.get().saturating_add(ms));
        let due = || SyncEvent::ReplayAskDue { document_id: id };

        state.ws_send(&ask(5));
        state.ws_send(&ask(3));
        state.ws_send(&ask(4));
        assert_eq!(asked(), [5], "the asks inside the window are held");
        pass(1_000);
        state.handle_sync_event(due());
        assert_eq!(
            asked(),
            Vec::<u64>::new(),
            "a timer that fires early asks nothing"
        );
        pass(250);
        state.handle_sync_event(due());
        assert_eq!(asked(), [3], "the lowest cursor, once the window passed");

        state.ws_send(&ask(6));
        let doc = state.documents.remove(&id).expect("held");
        pass(1_250);
        state.handle_sync_event(due());
        assert_eq!(asked(), Vec::<u64>::new(), "a document let go asks nothing");

        state.documents.insert(id, doc);
        state.ws_send(&ask(7));
        let _ = asked();
        state.handle_sync_event(SyncEvent::WsOpened);
        assert_eq!(asked(), [7], "a reopened socket asks at once");
    }

    /// `SYNC-153`: a stopped replay is asked again from the document's own
    /// cursor once its timer fires, and not before. A timer a later stop
    /// replaced asks nothing.
    #[test]
    fn a_stopped_replay_is_asked_again_from_the_cursor_when_its_timer_fires() {
        let (mut state, _rx, wire, id) = with_relay_document();
        state.handle_sync_event(stopped(id));
        let first = armed(&state, id);
        assert!(sent(&wire).is_empty(), "no retry before the timer");
        state.handle_sync_event(stopped(id));
        state.handle_sync_event(retry(id, first));
        assert!(sent(&wire).is_empty(), "a stale timer asks nothing");
        state.handle_sync_event(retry(id, armed(&state, id)));
        let asked = sent(&wire);
        assert_eq!(asked.len(), 1);
        assert!(matches!(
            asked[0],
            WsClientMsg::RequestMissing { document_id, after_seq } if document_id == id && after_seq.get() == 7
        ));
    }

    /// `SYNC-153`: the delay starts at 1 s and doubles. Five stops wait 31 s
    /// in all, and a sixth arms no timer (`ambre-spec-budgets.md` section 8).
    #[test]
    fn the_replay_retry_delay_doubles_up_to_its_budget() {
        let delays: Vec<Option<u64>> = (0..=6)
            .map(|stop| replay_retry_delay(ambre_core::Count::new(stop)).map(|d| d.get()))
            .collect();
        assert_eq!(
            delays,
            [
                None,
                Some(1_000),
                Some(2_000),
                Some(4_000),
                Some(8_000),
                Some(16_000),
                None
            ]
        );
        assert_eq!(delays.iter().flatten().sum::<u64>(), 31_000);
    }

    /// `SYNC-154`: past its budget a stopped replay reaches Logic as one
    /// error, and its timer asks nothing. A reopened socket counts afresh.
    #[test]
    fn a_replay_stopped_past_its_budget_reaches_logic_once() {
        let (mut state, rx, wire, id) = with_relay_document();
        for _ in 0..8 {
            state.handle_sync_event(stopped(id));
        }
        let errors = rx
            .try_iter()
            .filter(|e| {
                matches!(
                    e,
                    LogicEvent::ApiError {
                        failure: ambre_bus::ApiFailure::Relay {
                            status,
                            ..
                        },
                        ..
                    } if status.get() == 500
                )
            })
            .count();
        assert_eq!(errors, 1);
        state.handle_sync_event(retry(id, armed(&state, id)));
        assert!(sent(&wire).is_empty(), "no retry past the budget");

        state.handle_sync_event(SyncEvent::WsOpened);
        let _ = sent(&wire);
        state.handle_sync_event(stopped(id));
        assert_eq!(counted(&state, id), 1);
        state.pass_replay_window();
        state.handle_sync_event(retry(id, armed(&state, id)));
        assert!(matches!(
            sent(&wire)[..],
            [WsClientMsg::RequestMissing {
                after_seq,
                ..
            }] if after_seq.get() == 7
        ));
    }

    /// `SYNC-157`: a first replay given up is an open that failed. The
    /// document is let go, and neither a ready nor a generic error follows.
    #[test]
    fn a_first_replay_given_up_fails_the_open() {
        let (mut state, rx, wire, id) = with_relay_document();
        state
            .documents
            .get_mut(&id)
            .unwrap()
            .awaiting_initial_hydration = InitialReplay::Awaiting;
        for _ in 0..=REPLAY_RETRY_LIMIT.get() {
            state.handle_sync_event(stopped(id));
        }
        let told: Vec<LogicEvent> = rx.try_iter().collect();
        assert!(
            matches!(
                told[..],
                [LogicEvent::DocumentOpenFailed { document_id, cause: ambre_bus::OpenFailure::Transient, .. }]
                    if document_id == id
            ),
            "a stopped replay is no missing key (`SYNC-173`): {told:?}"
        );
        assert!(!state.documents.contains_key(&id), "nothing of it is kept");
        assert!(matches!(
            sent(&wire)[..],
            [WsClientMsg::Unsubscribe { document_id }] if document_id == id
        ));
    }

    /// `SYNC-158`: a stop past the one before starts the budget again, so a
    /// replay that keeps moving on is never given up. A stop at the same
    /// delta, or before it, still counts. A timer armed before the reset
    /// asks nothing after it.
    #[test]
    fn a_replay_that_moves_on_keeps_its_budget() {
        let (mut state, rx, wire, id) = with_relay_document();
        for after in 1..=12 {
            state.handle_sync_event(stopped_after(id, after));
            assert_eq!(counted(&state, id), 1, "stop after {after}");
        }
        assert_eq!(rx.try_iter().count(), 0, "a moving replay reports nothing");

        let before_reset = armed(&state, id);
        state.handle_sync_event(stopped_after(id, 12));
        state.handle_sync_event(stopped_after(id, 11));
        assert_eq!(counted(&state, id), 3);
        state.handle_sync_event(stopped_after(id, 20));
        assert_eq!(counted(&state, id), 1);
        state.handle_sync_event(retry(id, before_reset));
        assert!(sent(&wire).is_empty(), "a timer from before the reset");
        state.handle_sync_event(retry(id, armed(&state, id)));
        assert_eq!(sent(&wire).len(), 1);
    }

    /// `SYNC-160`: a subscription refused for want of access closes its
    /// document and reports this user removed from it. Another code, or a
    /// document not held here, stays a refusal.
    #[test]
    fn a_refused_resubscription_closes_its_document() {
        let (mut state, rx, _wire, id) = with_relay_document();
        let me = Id::<User>::mint();
        state.user_id = Some(me);
        let refused = |document_id, code| {
            SyncEvent::WsMessage(WsServerMsg::Error {
                document_id: Some(document_id),
                code,
            })
        };

        state.handle_sync_event(refused(id, RefusalCode::RateLimited));
        state.handle_sync_event(refused(Id::<Document>::mint(), RefusalCode::Forbidden));
        assert!(state.documents.contains_key(&id));
        state.handle_sync_event(refused(id, RefusalCode::Forbidden));
        assert!(!state.documents.contains_key(&id));

        let told: Vec<LogicEvent> = rx.try_iter().collect();
        assert!(
            matches!(
                told[..],
                [
                    LogicEvent::ApiError { failure: ambre_bus::ApiFailure::Relay { status: status_1, .. }, .. },
                    LogicEvent::ApiError { failure: ambre_bus::ApiFailure::Relay { status: status_2, .. }, .. },
                    LogicEvent::MemberRevoked { document_id, revoked_user_id },
                ] if document_id == id && revoked_user_id == me && status_1.get() == 429 && status_2.get() == 403
            ),
            "{told:?}"
        );
    }

    /// `SYNC-167`: a document the relay no longer holds is dropped and
    /// reported gone. The same refusal for a document not held stays one.
    #[test]
    fn a_not_found_refusal_for_a_held_document_reports_it_gone() {
        let (mut state, rx, _wire, id) = with_relay_document();
        let refused = |document_id| {
            SyncEvent::WsMessage(WsServerMsg::Error {
                document_id: Some(document_id),
                code: RefusalCode::NotFound,
            })
        };

        state.handle_sync_event(refused(Id::<Document>::mint()));
        assert!(state.documents.contains_key(&id));
        state.handle_sync_event(refused(id));
        assert!(!state.documents.contains_key(&id));

        let told: Vec<LogicEvent> = rx.try_iter().collect();
        assert!(
            matches!(
                told[..],
                [
                    LogicEvent::ApiError { failure: ambre_bus::ApiFailure::Relay { status, .. }, .. },
                    LogicEvent::DocumentGone { document_id },
                ] if document_id == id && status.get() == 404
            ),
            "{told:?}"
        );
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// `SYNC-059`: holding the inbound path reports every open document
    /// disconnected. The release reopens only while documents wait, no key
    /// setup is owed and no socket is open.
    #[test]
    fn the_inbound_hold_reports_the_documents_and_the_release_reopens_when_wanted() {
        let (mut state, rx) = with_open_document();
        let id = *state.documents.keys().next().expect("one document");
        state.hold_inbound();
        assert!(matches!(
            rx.try_iter().collect::<Vec<_>>().as_slice(),
            [
                LogicEvent::ConnectionStatus { document_id, connected: ambre_core::LinkState::Disconnected },
                LogicEvent::RelayLink { connected: ambre_core::LinkState::Disconnected },
            ]
                if *document_id == id
        ));
        state.setup_owed = crate::KeySetupDebt::Owed;
        state.release_inbound();
        assert_eq!(state.socket_opens.get(), 0, "a setup is owed");

        let (mut empty, _rx) = with_open_document();
        empty.documents.clear();
        empty.hold_inbound();
        empty.release_inbound();
        assert_eq!(empty.socket_opens.get(), 0, "no document waits");

        let (mut wanted, _rx) = with_open_document();
        wanted.hold_inbound();
        wanted.release_inbound();
        assert_eq!(wanted.socket_opens.get(), 1);
    }

    /// `SYNC-337`: the socket reports its link apart from any document, once
    /// per change. A session with no document open reports it all the same.
    #[test]
    fn the_socket_reports_its_link_apart_from_any_document() {
        let links = |rx: &ambre_bus::conduit::Receiver<LogicEvent>| {
            rx.try_iter()
                .filter_map(|event| match event {
                    LogicEvent::RelayLink { connected } => Some(connected),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let (mut state, rx) = with_open_document();
        state.documents.clear();
        state.handle_sync_event(SyncEvent::WsOpened);
        state.handle_sync_event(SyncEvent::WsOpened);
        assert_eq!(links(&rx), [ambre_core::LinkState::Connected]);

        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        state.handle_sync_event(closed(None));
        assert_eq!(links(&rx), [ambre_core::LinkState::Disconnected]);

        state.handle_sync_event(SyncEvent::WsOpened);
        assert_eq!(links(&rx), [ambre_core::LinkState::Connected]);
    }

    /// `SYNC-343`: a failed listing reaches the Logic thread as a failure of
    /// the listing, and any other failed request as one of the service plane.
    #[test]
    fn a_failed_listing_reaches_logic_as_a_failure_of_the_listing() {
        use ambre_bus::ApiRequest;
        let (mut state, rx) = with_open_document();
        for request in [ApiRequest::ListDocuments, ApiRequest::Rest] {
            state.handle_sync_event(SyncEvent::HttpError {
                id: ambre_bus::next_request(),
                request,
                failure: ambre_core::ApiFailure::NoAnswer,
            });
        }
        let failed: Vec<ApiRequest> = rx
            .try_iter()
            .filter_map(|event| match event {
                LogicEvent::ApiError {
                    request,
                    failure: ambre_core::ApiFailure::NoAnswer,
                    ..
                } => Some(request),
                _ => None,
            })
            .collect();
        assert_eq!(failed, [ApiRequest::ListDocuments, ApiRequest::Rest]);
    }

    /// `SYNC-070`: a dropped socket reports every open document disconnected.
    #[test]
    fn a_dropped_socket_reports_every_document_disconnected() {
        let (mut state, rx) = with_open_document();
        let id = *state.documents.keys().next().expect("one document");
        state.handle_sync_event(closed(Bounded::<CloseCode>::new(1006)));
        assert!(rx.try_iter().any(|event| matches!(
            event,
            LogicEvent::ConnectionStatus { document_id, connected: ambre_core::LinkState::Disconnected }
                if document_id == id
        )));
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// `SYNC-063`: a renewal that fails with no dev identity backs off, and
    /// the socket reopens once the wait is over.
    #[test]
    fn a_failed_renewal_backs_off_before_the_reopen() {
        let (mut state, _rx) = with_open_document();
        let now = std::rc::Rc::new(std::cell::Cell::new(0_u64));
        let clock = now.clone();
        state.clock = std::rc::Rc::new(move || Instant::<UnixMs>::new(clock.get()));
        state.handle_sync_event(SyncEvent::Reauthenticated {
            outcome: crate::Reauth::Failed,
        });
        now.set(249);
        state.handle_sync_event(SyncEvent::ReconnectNow);
        assert_eq!(state.socket_opens.get(), 0, "early: nothing reopens");
        now.set(250);
        state.handle_sync_event(SyncEvent::ReconnectNow);
        assert_eq!(state.socket_opens.get(), 1);
    }

    /// `SYNC-153`: a replay retry asks the relay for a document it holds,
    /// and never for a local one.
    #[test]
    fn a_replay_retry_asks_nothing_for_a_local_document() {
        let (mut state, _rx, wire, id) = with_relay_document();
        state.handle_sync_event(stopped(id));
        state.documents.get_mut(&id).expect("open").existence = crate::Existence::LocalOnly;
        let ticket = armed(&state, id);
        state.handle_sync_event(retry(id, ticket));
        assert!(
            !sent(&wire)
                .iter()
                .any(|m| matches!(m, WsClientMsg::RequestMissing { .. })),
            "a local document asked the relay"
        );
    }

    /// A removal or a share lists the user's channels again for a channel,
    /// and for no other kind of document (the Murmure layout spec).
    #[test]
    fn a_removal_or_a_share_lists_the_channels_again_for_a_channel_alone() {
        let (mut state, _rx, _wire, prose) = with_relay_document();
        let listed = |state: &SyncState| state.member_channels_asked.latest();
        let before = listed(&state);
        state.handle_ws_message(WsServerMsg::DocumentShared {
            document_id: Id::<Document>::mint(),
            doc_type: DocType::Prose,
        });
        assert_eq!(listed(&state), before, "a prose share");
        state.handle_ws_message(WsServerMsg::DocumentShared {
            document_id: Id::<Document>::mint(),
            doc_type: DocType::Murmure,
        });
        let after_share = listed(&state);
        assert_ne!(after_share, before, "a channel share");

        let forbidden = |document_id| WsServerMsg::Error {
            document_id: Some(document_id),
            code: RefusalCode::Forbidden,
        };
        state.handle_ws_message(forbidden(prose));
        assert_eq!(listed(&state), after_share, "a prose removal");
        let meta = Id::<Document>::mint();
        state.documents.insert(
            meta,
            SyncDocumentState::new(
                meta,
                DocumentKey::generate(),
                DocType::Murmure,
                crate::Existence::OnRelay,
            ),
        );
        state.handle_ws_message(forbidden(meta));
        assert_ne!(listed(&state), after_share, "a channel removal");
    }

    /// The answer to a segment close names whether the successor was created
    /// or fetched, as the relay said (the Murmure segments spec).
    #[test]
    fn a_closed_segment_reaches_logic_with_how_its_successor_came() {
        let (mut state, rx) = with_open_document();
        for (created, successor) in [
            (ambre_core::Creation::Created, ambre_bus::Successor::Created),
            (
                ambre_core::Creation::Existing,
                ambre_bus::Successor::Fetched,
            ),
        ] {
            state.handle_sync_event(SyncEvent::SegmentClosed {
                channel_id: Id::<ambre_core::id::Channel>::mint(),
                closing: Id::<ambre_core::id::Segment>::mint(),
                result: Ok(crate::http::ClosedSegmentResponse {
                    active: Id::<ambre_core::id::Segment>::mint(),
                    created,
                }),
            });
            assert!(matches!(
                rx.try_iter().collect::<Vec<_>>().as_slice(),
                [LogicEvent::SegmentClosed { successor: got, .. }] if *got == successor
            ));
        }
    }

    /// `SYNC-128`: a members answer that says a rotation is owed records the
    /// debt for a writer alone, and an answer that says none records none.
    #[test]
    fn a_members_answer_records_an_owed_rotation_for_a_writer_alone() {
        let answer = |document_id, rotation_owed| SyncEvent::DocumentMembersReady {
            id: None,
            asked: ambre_core::Issuer::<crate::generation::Listing>::default().issue(),
            document_id,
            word: crate::membership_log::SpaceWord::default(),
            rotation_owed,
            members: Vec::new(),
            signing_keys: Vec::new(),
            heads: Default::default(),
            writers: Default::default(),
            departed: None,
            revoked: None,
            root: Default::default(),
        };
        for (role, owed, records) in [
            (
                ambre_bus::Role::Editor,
                ambre_core::RotationDebt::Owed,
                true,
            ),
            (
                ambre_bus::Role::Viewer,
                ambre_core::RotationDebt::Owed,
                false,
            ),
            (
                ambre_bus::Role::Editor,
                ambre_core::RotationDebt::Settled,
                false,
            ),
        ] {
            let (mut state, _rx) = with_open_document();
            let id = *state.documents.keys().next().expect("one document");
            state.documents.get_mut(&id).expect("open").role = role;
            state.handle_sync_event(answer(id, owed));
            assert_eq!(
                state.documents[&id].rekey.owes(),
                records,
                "{role:?} {owed:?}"
            );
        }
    }

    /// `SRV-183`: a socket refusal reaches Logic with the status its code
    /// answers.
    #[test]
    fn a_socket_refusal_reaches_logic_with_its_status() {
        let (mut state, rx, _wire, id) = with_relay_document();
        state.handle_sync_event(SyncEvent::WsMessage(WsServerMsg::Error {
            document_id: Some(id),
            code: RefusalCode::PayloadTooLarge,
        }));
        let told: Vec<LogicEvent> = rx.try_iter().collect();
        assert!(matches!(
            told[..],
            [LogicEvent::ApiError {
                failure: ambre_bus::ApiFailure::Relay {
                    status,
                    ..
                },
                ..
            }] if status.get() == 413
        ));
    }
}
