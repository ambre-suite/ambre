//! The first frame authenticates the socket. A loop then dispatches each
//! frame, and the close drops every route the socket held.

use super::*;

/// HTTP upgrade handler. The socket address carries no credential. The access
/// token arrives as the socket's first frame, so no proxy record, log line or
/// URL holds it (`ambre-spec-session.md`, `SRV-031`). A query on the address
/// is never read.
pub async fn ws_upgrade(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    // Bound the inbound message so the server never buffers an oversized one
    // (axum defaults to 64 MiB). The delta ciphertext cap is enforced per-message
    // in `handle_update`. This is the outer envelope guard, sized with headroom
    // for the wire framing (version byte, postcard tag, public_data) around a
    // `delta_max_size` ciphertext.
    let max_frame = state
        .config
        .delta_max_size
        .saturating_len()
        .to_usize()
        .saturating_add(64 * 1024);
    let ws = ws.max_message_size(max_frame).max_frame_size(max_frame);
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

/// How long an open socket may wait for the frame that authenticates it.
pub(super) const AUTH_DEADLINE: Duration = Duration::from_secs(10);

/// Why the first frame of a socket opens no session.
enum FirstFrameRefusal {
    /// The frame opens on an older wire version than the relay's (`SRV-269`).
    OlderWire,
    /// Any other refusal: no frame, another message, or a session refused.
    Session(AppError),
}

/// The session the socket's first frame opens. A first frame other than
/// `Authenticate`, one that does not decode, or none before the deadline is
/// refused as unauthorized. A frame of an older wire version is refused apart,
/// so the client is told to update rather than to renew (`SRV-269`).
async fn authenticate_first_frame(
    state: &AppState,
    socket: &mut WebSocket,
    connection: &ConnectionId,
) -> Result<(auth::AuthSession, TimeSpan<Sec>, SessionWatch), FirstFrameRefusal> {
    let first = tokio::time::timeout(AUTH_DEADLINE, payload::first_frame(socket))
        .await
        .ok()
        .flatten()
        .ok_or(FirstFrameRefusal::Session(AppError::Unauthorized))?;
    match first.client_msg() {
        Ok(WsClientMsg::Authenticate { token }) => {
            let session =
                auth::authenticate_token(state, &token).map_err(FirstFrameRefusal::Session)?;
            let left = auth::token_left(state, &token, crate::s3::unix_now())
                .map_err(FirstFrameRefusal::Session)?;
            // The token check reads no store (`SRV-090`), so a socket asks
            // apart whether the user ended the session (`SRV-467`).
            let watch = SessionWatch::open(state, session.user_id, session.session, connection)
                .await
                .map_err(FirstFrameRefusal::Session)?;
            Ok((session, left, watch))
        }
        Err(ambre_protocol::ws::WireDecodeError::UnsupportedVersion(version))
            if version < ambre_protocol::version::CURRENT_VERSION.get() =>
        {
            Err(FirstFrameRefusal::OlderWire)
        }
        _ => Err(FirstFrameRefusal::Session(AppError::Unauthorized)),
    }
}

/// A document whose unsubscribe makes the socket loop panic, so a test can
/// force the failure `SRV-101` is about.
#[cfg(test)]
pub(crate) const PANIC_DOCUMENT: Id<Document> = Id::<Document>::from_bytes([0xff; 16]);

/// The close code a refused upgrade sends for `error`. The code carries its
/// reason text.
fn refusal_close(error: &AppError) -> Bounded<CloseCode> {
    match error {
        AppError::SetupRequired => Bounded::<CloseCode>::SETUP_REQUIRED,
        _ => Bounded::<CloseCode>::UNAUTHORIZED,
    }
}

/// Why the loop of a socket stopped.
#[derive(Clone, Copy, PartialEq, Eq)]
enum SocketEnd {
    /// The user ended the session: the client is told (`SRV-467`).
    SessionEnded,
    /// The peer left, the token expired, or a route was lost.
    Dropped,
}

/// How long the close frame of an ended session may take to leave.
const CLOSE_GRACE: Duration = Duration::from_secs(2);

async fn handle_ws(mut socket: WebSocket, state: Arc<AppState>) {
    let connection_id = ConnectionId::new();
    let first = authenticate_first_frame(&state, &mut socket, &connection_id).await;
    let (session, token_left, mut watch) = match first {
        Ok(s) => s,
        Err(FirstFrameRefusal::OlderWire) => {
            // An older client cannot read the close code below, which it does
            // not know. It reads the version byte of any frame, and a newer one
            // tells it to install an update and stop reconnecting (`SYNC-137`).
            tracing::debug!("WS refused a client of an older wire version");
            let refusal = WsServerMsg::Error {
                document_id: None,
                code: RefusalCode::BadRequest,
            };
            let _ = socket
                .send(StoredPayload::server_msg(&refusal).into_message())
                .await;
            let code = Bounded::<CloseCode>::UPDATE_REQUIRED;
            let _ = socket
                .send(Message::Close(Some(axum::extract::ws::CloseFrame {
                    code: code.get(),
                    reason: code.reason().unwrap_or_default().into(),
                })))
                .await;
            return;
        }
        Err(FirstFrameRefusal::Session(e)) => {
            // The refusal never reaches `AppError::into_response`, so log it here
            // by severity: a rejected session is routine, a server fault is loud.
            match e {
                AppError::Unauthorized
                | AppError::SessionExpired
                | AppError::SessionEnded
                | AppError::SetupRequired => {
                    tracing::debug!("WS auth rejected: {e}")
                }
                _ => tracing::error!("WS auth failed (server fault): {e}"),
            }
            // Tell the client explicitly why the socket was refused, with an
            // application close code, instead of a generic network drop.
            let code = refusal_close(&e);
            let _ = socket
                .send(Message::Close(Some(axum::extract::ws::CloseFrame {
                    code: code.get(),
                    reason: code.reason().unwrap_or_default().into(),
                })))
                .await;
            return;
        }
    };

    // Counted until the session ends, whichever path ends it (`SRV-257`).
    let _open = crate::metrics::OpenSocket::of(crate::metrics::Socket::Document);
    let (outbound_tx, mut outbound_rx) = mpsc::channel::<StoredPayload>(256);

    let user_id = session.user_id;

    let mut conn = WsConnectionState {
        user_id,
        signing_pubkey: session.signing_pubkey,
        doc_subscriptions: HashSet::new(),
        doc_access_verified_at: HashMap::new(),
        doc_write: HashMap::new(),
        last_replay_at: HashMap::new(),
        msg_bucket: TokenBucket::new(state.config.ws_msg_burst, state.config.ws_msg_rate_per_sec),
        clock_fences: ClockFences::default(),
        doc_channels: HashMap::new(),
        stored_counts: crate::storage_cap::StoredCounts::default(),
        push_device: None,
    };

    let (mut ws_sink, mut ws_stream) = socket.split();

    let (close_tx, mut close_rx) = mpsc::channel::<Bounded<CloseCode>>(1);
    let mut outbound_handle = tokio::spawn(async move {
        loop {
            tokio::select! {
                biased;
                Some(code) = close_rx.recv() => {
                    let _ = ws_sink
                        .send(Message::Close(Some(axum::extract::ws::CloseFrame {
                            code: code.get(),
                            reason: code.reason().unwrap_or_default().into(),
                        })))
                        .await;
                    break;
                }
                bytes = outbound_rx.recv() => {
                    let Some(bytes) = bytes else { break };
                    if ws_sink.send(bytes.into_message()).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Live broadcasts (a peer's update / ephemeral / membership change) are
    // published to Redis PubSub by the writer's connection. THIS connection
    // registers its outbound queue with the process-wide hub for every topic
    // it watches. The hub holds the single Redis subscriber per topic, and
    // fans each message in-process to all registered connections. (The writer's
    // own broadcast is echoed back to it too; a client's CRDT import of its own
    // ops is an idempotent no-op.)
    let pubsub = state.pubsub.clone();

    // Personal topic: subscribe for the whole session so server-initiated
    // pushes reach this connection even when no document is open. A
    // `DocumentShared` on a fresh invite is one.
    // A topic the hub cannot route ends the socket, which the client reopens:
    // left open, it would miss every broadcast on that topic (`SRV-101`).
    let routed = pubsub
        .subscribe(
            Topic::user(&user_id),
            connection_id.clone(),
            outbound_tx.clone(),
        )
        .await;

    // A panic while serving one frame ends this socket alone (`SRV-101`). It
    // still reaches the cleanup below, so the hub stops routing to it and its
    // peers hear it leave.
    let serve = async {
        if routed.is_err() {
            return SocketEnd::Dropped;
        }
        // The membership of each watched document is read again on this period, so a
        // removal stops the broadcasts of a silent socket too (`SRV-043`).
        let mut sweep = tokio::time::interval(MEMBERSHIP_RECHECK_TTL);
        sweep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        // The first tick fires at once, and every membership was just read.
        sweep.reset();
        // The socket ends when the token that opened it expires. The client
        // renews, and its next socket opens under the fresh token. A stolen
        // token thus opens no socket that outlives it, a sign-out or a
        // revoked refresh token (`SRV-303`).
        let expiry = tokio::time::sleep(token_left.to_duration());
        tokio::pin!(expiry);
        loop {
            let frame = tokio::select! {
                frame = payload::next_frame(&mut ws_stream) => frame,
                () = watch.ended() => return SocketEnd::SessionEnded,
                _ = sweep.tick() => {
                    if watch.ended_unheard(&state).await {
                        return SocketEnd::SessionEnded;
                    }
                    access::sweep_revoked(&state, &mut conn, &connection_id).await;
                    // The claim of the device lapses unless renewed, so an
                    // instance that dies leaves it silent for one claim at
                    // most (`PUSH-008`).
                    if let Some(device) = &conn.push_device {
                        claim_device(&state, device, &connection_id).await;
                    }
                    continue;
                }
                () = &mut expiry => {
                    tracing::debug!("WS session ended at the expiry of its token");
                    break;
                }
            };
            let Some(frame) = frame else {
                break;
            };
            let client_msg = match frame.client_msg() {
                Ok(m) => m,
                Err(e) => {
                    let detail = format!("decode error: {e:?}");
                    refuse(&outbound_tx, None, RefusalCode::BadRequest, &detail).await;
                    continue;
                }
            };

            // Per-connection message rate limit (#1). Spend one token per inbound
            // message before dispatching. An open socket is otherwise unbounded, and an
            // `Update`/`Ephemeral` flood turns into a Postgres + Redis + S3 + fan-out
            // amplification. When the bucket is empty we reject with 429 and drop the
            // message before any handler (and any durable write) runs. The token costs
            // no Redis round-trip; it lives entirely on `conn`.
            if !conn.msg_bucket.try_consume(Instant::now()) {
                let detail = "message rate limit exceeded";
                refuse(&outbound_tx, None, RefusalCode::RateLimited, detail).await;
                continue;
            }

            #[cfg(test)]
            if matches!(
                client_msg,
                WsClientMsg::Unsubscribe { document_id } if document_id == PANIC_DOCUMENT
            ) {
                panic!("forced by a test");
            }

            // The document a frame names, when this connection watches it. A
            // frame whose membership check fails drops that subscription, and
            // its hub routes go with it below (`SRV-301`).
            let watched = match &client_msg {
                WsClientMsg::Update(update) => Some(update.public_data.document_id),
                WsClientMsg::Ephemeral(eph) => Some(eph.public_data.document_id),
                WsClientMsg::RequestMissing { document_id, .. } => Some(*document_id),
                WsClientMsg::Routed { update, .. } => Some(update.public_data.document_id),
                _ => None,
            }
            .filter(|doc| conn.doc_subscriptions.contains(doc));

            match client_msg {
                WsClientMsg::Subscribe { document_id } => {
                    handle_subscribe(&state, &mut conn, document_id, &outbound_tx).await;
                    // Start forwarding this doc's live broadcasts only if access was
                    // granted (handle_subscribe records the subscription on success).
                    if conn.doc_subscriptions.contains(&document_id)
                        && pubsub
                            .subscribe(
                                Topic::document(&document_id),
                                connection_id.clone(),
                                outbound_tx.clone(),
                            )
                            .await
                            .is_err()
                    {
                        break;
                    }
                    // A document of a channel also hears the activity of its
                    // threads. The hub keeps one route per socket and topic,
                    // so a second document of the channel adds none.
                    if let Some(channel) = conn.channel_of(&document_id)
                        && pubsub
                            .subscribe(
                                Topic::channel(&channel),
                                connection_id.clone(),
                                outbound_tx.clone(),
                            )
                            .await
                            .is_err()
                    {
                        break;
                    }
                }
                WsClientMsg::Unsubscribe { document_id } => {
                    // Announce the departure to the peers still on the document
                    // before the subscription goes (`PRESENCE-014`). Their live
                    // set then drops this peer at once, rather than on a timeout.
                    if conn.doc_subscriptions.contains(&document_id) {
                        announce_departure(&state, &document_id, &conn.signing_pubkey).await;
                    }
                    let channel = conn.channel_of(&document_id);
                    handle_unsubscribe(&mut conn, document_id);
                    pubsub
                        .unsubscribe(Topic::document(&document_id), connection_id.clone())
                        .await;
                    if let Some(channel) = channel
                        && !conn.watches_channel(&channel)
                    {
                        pubsub
                            .unsubscribe(Topic::channel(&channel), connection_id.clone())
                            .await;
                    }
                }
                WsClientMsg::Update(update) => {
                    tracing::debug!(
                        "[Server<-Sync] WS Update doc={} author={} clock={}",
                        update.public_data.document_id,
                        update.public_data.pub_key.to_hex(),
                        update.public_data.clock.get(),
                    );
                    handle_update(&state, &mut conn, update, &outbound_tx).await;
                }
                WsClientMsg::ClockResync {
                    document_id,
                    signature,
                } => conn.clock_fences.answer(document_id, &signature),
                WsClientMsg::Ephemeral(eph) => {
                    handle_ephemeral(&state, &mut conn, eph).await;
                }
                WsClientMsg::RequestMissing {
                    document_id,
                    after_seq,
                } => {
                    handle_request_missing(&state, &mut conn, document_id, after_seq, &outbound_tx)
                        .await;
                }
                WsClientMsg::Routed { update, route } => {
                    handle_routed_update(
                        &state,
                        &mut conn,
                        update,
                        Posting::Message(route),
                        &outbound_tx,
                    )
                    .await;
                }
                WsClientMsg::PushDevice { subscription } => {
                    name_device(&state, &mut conn, subscription, &connection_id).await;
                }
                // The session is bound once, by the first frame. A later token
                // changes nothing on this connection.
                WsClientMsg::Authenticate { .. } => {}
            }
            if let Some(doc) = watched {
                access::drop_lost_routes(&state, &mut conn, doc, &connection_id).await;
            }
        }
        SocketEnd::Dropped
    };
    let end = crate::supervise::contained("socket", serve).await;
    if end == Some(SocketEnd::SessionEnded) {
        tracing::debug!("WS closed: the user ended its session");
        // The close code of a refused session. The client renews, and the
        // refusal of the renewal tells it why (`SRV-466`).
        let _ = close_tx.send(Bounded::<CloseCode>::UNAUTHORIZED).await;
        let _ = tokio::time::timeout(CLOSE_GRACE, &mut outbound_handle).await;
    }
    watch.close(&state).await;

    // Deregister every topic this connection watched from the hub (the hub
    // drops its Redis subscription when the last interested connection leaves).
    for doc_id in &conn.doc_subscriptions {
        // A closed connection is a departure from every document it watched
        // (`PRESENCE-014`). The peers still there hear it now, instead of
        // waiting out the presence field's TTL.
        announce_departure(&state, doc_id, &conn.signing_pubkey).await;
        pubsub
            .unsubscribe(Topic::document(doc_id), connection_id.clone())
            .await;
    }
    let channels: HashSet<Id<Channel>> = conn.doc_channels.values().map(|(c, _)| *c).collect();
    for channel in &channels {
        pubsub
            .unsubscribe(Topic::channel(channel), connection_id.clone())
            .await;
    }
    pubsub
        .unsubscribe(Topic::user(&user_id), connection_id.clone())
        .await;
    if let Some(device) = &conn.push_device
        && let Err(e) = redis_ops::device_offline(&state.redis, device, &connection_id).await
    {
        tracing::warn!("push device release failed: {e}");
    }
    outbound_handle.abort();
}

/// Records the device a socket names, once the relay checked that the
/// subscription belongs to the caller (`PUSH-008`). A subscription of
/// another account, or a second name, is ignored: a socket holds one device.
async fn name_device(
    state: &AppState,
    conn: &mut WsConnectionState,
    subscription: Id<ambre_core::id::PushSubscription>,
    connection_id: &ConnectionId,
) {
    if conn.push_device.is_some() {
        return;
    }
    match db::owns_subscription(&state.db, &conn.user_id, &subscription).await {
        Ok(true) => {
            claim_device(state, &subscription, connection_id).await;
            conn.push_device = Some(subscription);
        }
        Ok(false) => tracing::debug!("a socket named a subscription it does not own"),
        Err(e) => tracing::warn!("push device check failed: {e}"),
    }
}

/// Claims, or renews, the device of a socket as online (`PUSH-008`).
async fn claim_device(
    state: &AppState,
    device: &Id<ambre_core::id::PushSubscription>,
    connection_id: &ConnectionId,
) {
    if let Err(e) = redis_ops::device_online(&state.redis, device, connection_id).await {
        tracing::warn!("push device claim failed: {e}");
    }
}

/// The unit tests of the device a socket names.
#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
