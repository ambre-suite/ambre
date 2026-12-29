use super::*;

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
        for (doc_id, after_seq) in self
            .documents
            .iter()
            .filter(|(_, d)| d.existence == crate::Existence::OnRelay)
            .map(|(id, d)| (*id, d.numbers.through()))
            .collect::<Vec<_>>()
        {
            self.ws_send(&WsClientMsg::Subscribe {
                document_id: doc_id,
            });
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id: doc_id,
                after_seq,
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
    pub(super) fn follow(&mut self, next: lifecycle::Next) {
        match next {
            lifecycle::Next::Idle => {}
            lifecycle::Next::Open => {
                // Only when still wanted and not already reopened. A timer
                // armed before a setup refusal must not retry it.
                if self.ws.is_none()
                    && self.socket_demand() == lifecycle::Demand::Needed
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
    pub(super) fn close_quietly(&mut self, reason: &str) {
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
            && self.socket_demand() == lifecycle::Demand::Needed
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
        // A hold of ours keeps the frames it stops, and sends them at the
        // reopen (`SYNC-059`).
        if self.inbound_held != crate::InboundHold::Held {
            for doc_state in self.documents.values_mut() {
                doc_state.rekey.link_lost();
            }
        }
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
    pub(super) fn report_relay_link(&mut self, link: ambre_core::LinkState) {
        if self.relay_link == Some(link) {
            return;
        }
        self.relay_link = Some(link);
        self.send_to_logic(LogicEvent::RelayLink { connected: link });
    }

    /// Whether the worker still needs its socket: as long as it holds a
    /// session, with or without an open document (`SYNC-395`). The socket can
    /// drop before the settings document opens, and that open sends what it
    /// holds on the same socket.
    fn socket_demand(&self) -> lifecycle::Demand {
        if self.signing_key.is_some() {
            lifecycle::Demand::Needed
        } else {
            lifecycle::Demand::Unneeded
        }
    }

    /// Hands a close with `code`, or an error with none, to the lifecycle,
    /// then carries out what it decided.
    pub(super) fn socket_closed(&mut self, code: Option<Bounded<CloseCode>>) {
        let demand = self.socket_demand();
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
    pub(super) fn adopt_new_keys(
        &mut self,
        master_seed: MasterSeed,
        signing_key: SigningKey,
        exchange_key: StaticSecret,
        tokens: http::TokenPair,
    ) {
        self.hold_keys(master_seed, signing_key, exchange_key);
        self.hold_tokens(tokens);
        self.setup_owed = KeySetupDebt::Settled;
        self.open_websocket();
        self.flush_pending_opens();
    }

    // -- Inbound: Server -> Sync (WebSocket demux) -----------------------------
}
