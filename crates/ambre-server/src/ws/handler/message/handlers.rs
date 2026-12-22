// ambre-server/src/ws/handler/message/handlers.rs
use super::*;

// Per-message WebSocket handlers (subscribe/update/ephemeral) and their unit
// tests. The replay answers in `replay.rs`, the membership checks in
// `access.rs`.

/// The answer to a refused wire message: its code and its document alone
/// (`SRV-183`). The detail reaches the log at debug, never the wire.
pub(crate) fn refusal(document_id: Option<Id<Document>>, code: RefusalCode) -> WsServerMsg {
    WsServerMsg::Error { document_id, code }
}

/// Sends [`refusal`] and logs `detail`, which holds no content (`SRV-170`).
pub(crate) async fn refuse(
    outbound_tx: &mpsc::Sender<StoredPayload>,
    document_id: Option<Id<Document>>,
    code: RefusalCode,
    detail: &str,
) {
    tracing::debug!(?document_id, %code, detail, "wire message refused");
    let _ = outbound_tx
        .send(StoredPayload::server_msg(&refusal(document_id, code)))
        .await;
}

/// The answer to a delta refused before it took a sequence number: its
/// document, its signature and its code (`SRV-185`). The author learns which
/// edit the relay lacks.
pub(crate) fn delta_refusal(update: &ambre_protocol::Update, code: RefusalCode) -> WsServerMsg {
    WsServerMsg::DeltaRefused {
        document_id: update.public_data.document_id,
        signature: update.signature,
        code,
    }
}

/// Sends [`delta_refusal`] and logs `detail`, which holds no content
/// (`SRV-170`).
async fn refuse_delta(
    outbound_tx: &mpsc::Sender<StoredPayload>,
    update: &ambre_protocol::Update,
    code: RefusalCode,
    detail: &str,
) {
    let document_id = update.public_data.document_id;
    tracing::debug!(%document_id, %code, detail, "delta refused");
    crate::metrics::RELAY
        .deltas
        .inc(crate::metrics::Delta::Refused);
    let _ = outbound_tx
        .send(StoredPayload::server_msg(&delta_refusal(update, code)))
        .await;
}

/// Orders a replay page and keeps the run of deltas before the first one that
/// could not be read. Returns that run and the unreadable seq, if any, so the
/// page never carries a hole the caller cannot see (`SRV-041`).
pub(crate) fn contiguous_prefix(
    mut fetched: Vec<(
        ambre_core::Seq<ambre_core::Relay>,
        Option<ambre_protocol::SeqUpdate>,
    )>,
) -> (
    Vec<ambre_protocol::SeqUpdate>,
    Option<ambre_core::Seq<ambre_core::Relay>>,
) {
    fetched.sort_by_key(|(seq, _)| *seq);
    let mut prefix = Vec::with_capacity(fetched.len());
    for (seq, update) in fetched {
        match update {
            Some(update) => prefix.push(update),
            None => return (prefix, Some(seq)),
        }
    }
    (prefix, None)
}

/// The documents whose later deltas this socket drops after a refused clock,
/// each with the signature of the delta refused (`SRV-169`).
///
/// Two sessions of one user share one clock. When one session's delta is
/// refused, the deltas it sent behind it may fit the clock the other session
/// left. Accepted, they would land ahead of the refused delta they build on.
/// So the socket drops them until the author answers the refusal.
#[derive(Debug, Default)]
pub(crate) struct ClockFences(
    HashMap<Id<Document>, FixedBytes<ambre_protocol::messages::Signature>>,
);

impl ClockFences {
    /// The delta signed `signature` was refused for its clock.
    pub(crate) fn raise(
        &mut self,
        document_id: Id<Document>,
        signature: FixedBytes<ambre_protocol::messages::Signature>,
    ) {
        self.0.insert(document_id, signature);
    }

    /// Raises the fence when `answer` names a delta that took no clock: one
    /// refused for its clock, or one the relay failed to sequence. The deltas
    /// behind it would land ahead of it once sent again (`SRV-169`, `SRV-186`).
    pub(crate) fn raise_for(&mut self, answer: &WsServerMsg) {
        match answer {
            WsServerMsg::ClockRefused {
                document_id,
                signature,
                ..
            }
            | WsServerMsg::DeltaRefused {
                document_id,
                signature,
                ..
            } => self.raise(*document_id, *signature),
            _ => {}
        }
    }

    /// Whether the socket drops this document's deltas.
    pub(crate) fn holds(&self, document_id: &Id<Document>) -> bool {
        self.0.contains_key(document_id)
    }

    /// The author answered the refusal of the delta signed `signature`. Only
    /// the answer to the delta that raised the fence lifts it, so a late
    /// answer to an earlier refusal never opens a later fence.
    pub(crate) fn answer(
        &mut self,
        document_id: Id<Document>,
        signature: &FixedBytes<ambre_protocol::messages::Signature>,
    ) {
        if self.0.get(&document_id) == Some(signature) {
            self.0.remove(&document_id);
        }
    }

    /// The socket left the document: nothing it sends there is read.
    pub(crate) fn forget(&mut self, document_id: &Id<Document>) {
        self.0.remove(document_id);
    }
}

/// The frame an update refused at clock validation sends back.
///
/// The client acts on a refused clock. So the refusal names the delta by its
/// signature, and carries the expected and the received clock (`SRV-037`).
/// A store failure names the delta with a bare internal code, so the author
/// sends it again (`SRV-186`). The store's name and text stay in the log
/// (`SRV-081`, `SRV-020`).
///
/// A document that owes a rotation refuses the frame for its key. The refusal
/// names the key and the clock, so the author seals that frame again under the
/// next key (`SRV-123`, `ambre-spec-sync.md`, `SYNC-129`).
pub(crate) fn update_refusal(update: &ambre_protocol::Update, e: &AppError) -> WsServerMsg {
    let doc_id = &update.public_data.document_id;
    match e {
        AppError::RotationOwed => WsServerMsg::KeyRefused {
            document_id: *doc_id,
            key_id: update.public_data.key_id,
            clock: update.public_data.clock,
        },
        AppError::ClockMismatch { expected, got } => WsServerMsg::ClockRefused {
            document_id: *doc_id,
            clock: *got,
            expected: *expected,
            signature: update.signature,
        },
        // The document is being deleted (`SRV-017`).
        AppError::NotFound { .. } => refusal(Some(*doc_id), RefusalCode::NotFound),
        // A finalize lease locked the segment: the refusal names the lock
        // and the delta, so the author sends it elsewhere (`SRV-115`).
        AppError::SegmentLocked => delta_refusal(update, RefusalCode::SegmentLocked),
        _ => {
            tracing::error!("clock validation failed: {e}");
            delta_refusal(update, RefusalCode::InternalError)
        }
    }
}

/// The frame a refused subscription answers. A store failure reaches the
/// client as a bare internal error, its cause kept to the log (`SRV-096`).
pub(crate) fn subscribe_refusal(document_id: Id<Document>, e: &AppError) -> WsServerMsg {
    if e.is_infrastructure() {
        tracing::error!("subscribe access check failed: {e}");
        return refusal(Some(document_id), RefusalCode::InternalError);
    }
    // One answer whatever the cause, so a refusal never tells a stranger the
    // document exists (`SRV-005`).
    tracing::debug!("subscribe refused doc={document_id}: {e}");
    refusal(Some(document_id), RefusalCode::Forbidden)
}

pub(crate) async fn handle_subscribe(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    document_id: Id<Document>,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    let role = match verify_document_access(&state.db, document_id, conn.user_id).await {
        Ok(role) => role,
        Err(e) => {
            let err = StoredPayload::server_msg(&subscribe_refusal(document_id, &e));
            let _ = outbound_tx.send(err).await;
            return;
        }
    };
    // Rehydrate the clock-validation state if Redis is cold but Postgres kept the delta
    // history (for example a Redis restart). Clients replay their persisted deltas on
    // reconnect, and advance their local clock past what a freshly-empty Redis knows.
    // Without reseeding, their next update fails CLOCK_MISMATCH forever. Done before the
    // client can send any update (subscribe precedes updates), and idempotent (MAX
    // semantics), so concurrent subscribers cannot lower a value.
    match redis_ops::clock_state_is_cold(&state.redis, &document_id).await {
        Ok(true) => match db::get_clock_state(&state.db, &document_id).await {
            Ok(clock_state) => {
                if let Err(e) = redis_ops::seed_clock_state(
                    &state.redis,
                    &document_id,
                    clock_state.max_seq,
                    &clock_state.author_clocks,
                )
                .await
                {
                    tracing::error!(error = %e, "subscribe: clock state rehydrate failed");
                }
            }
            Err(e) => tracing::error!(error = %e, "subscribe: clock state load failed"),
        },
        Ok(false) => {}
        Err(e) => tracing::error!(error = %e, "subscribe: clock state cold check failed"),
    }
    // Rewrite the mirror of an owed rotation from the register, before this
    // client can send. A reset of the ephemeral store then loses the debt only
    // until the next subscribe (`SRV-123`).
    let mirrored = match db::rotation_owed(&state.db, &document_id).await {
        Ok(owed) => {
            let debt = redis_ops::RotationDebt::from_bool(owed);
            redis_ops::mirror_rotation_owed(&state.redis, &document_id, debt).await
        }
        Err(e) => Err(e),
    };
    if let Err(e) = mirrored {
        tracing::error!(error = %e, "subscribe: rotation debt mirror failed");
    }
    // The same for the lock of a segment: a reset of the ephemeral store
    // lets deltas in only until the next subscribe (`SRV-114`). A lock holds
    // for good, so the mirror is only ever set.
    let locked = match db::segment_locked(&state.db, &document_id).await {
        Ok(true) => redis_ops::mirror_segment_lock(&state.redis, &document_id).await,
        Ok(false) => Ok(()),
        Err(e) => Err(e),
    };
    if let Err(e) = locked {
        tracing::error!(error = %e, "subscribe: segment lock mirror failed");
    }

    // Count this session once, however often it re-subscribes: its departure
    // is announced only when no other session of the same key still watches
    // (`PRESENCE-015`). A failed count is logged; the departure then fails open.
    if conn.doc_subscriptions.insert(document_id)
        && let Err(e) =
            redis_ops::doc_session_open(&state.redis, &document_id, &conn.signing_pubkey).await
    {
        tracing::error!(error = %e, "subscribe: session count failed");
    }
    conn.doc_access_verified_at
        .insert(document_id, Instant::now());
    // Where the document sits in a channel is read once. The socket then hears
    // the activity of the channel's threads, and a thread's delta signals it
    // (`SRV-161`). A failed read leaves the document outside every
    // channel, so it signals nothing.
    match db::channel_place(&state.db, &document_id).await {
        Ok(Some(place)) => {
            conn.doc_channels.insert(document_id, place);
        }
        Ok(None) => {}
        Err(e) => tracing::error!(error = %e, "subscribe: channel place read failed"),
    }
    // Cache the write capability so `handle_update` can reject a read-only
    // (`viewer`) member's delta without re-hitting the database per message.
    conn.doc_write.insert(document_id, DocWrite::of(role));
    let ack = StoredPayload::server_msg(&WsServerMsg::Subscribed { document_id });
    let _ = outbound_tx.send(ack).await;
}

pub(crate) fn handle_unsubscribe(conn: &mut WsConnectionState, document_id: Id<Document>) {
    conn.doc_subscriptions.remove(&document_id);
    conn.doc_access_verified_at.remove(&document_id);
    conn.doc_write.remove(&document_id);
    conn.clock_fences.forget(&document_id);
    conn.doc_channels.remove(&document_id);
    conn.stored_counts.forget(&document_id);
}

/// Tell everyone still watching `document_id` that this connection's peer
/// stopped (`PRESENCE-014`): drop their presence field and broadcast one
/// `PeerLeft`. Called on a clean unsubscribe and once per subscription when the
/// connection closes.
///
/// One user signs every session with the same key. A session that closes while
/// another of that key still watches announces nothing. Its presence field then
/// stays for the session that remains (`PRESENCE-015`).
///
/// The message carries the document id and the author key, both of which the
/// relay already routes on, and nothing else (`ZK-001`). Fire-and-forget: a
/// failed Redis call leaves the peer to age out of the live set, which is what
/// happened before this message existed.
pub(crate) async fn announce_departure(
    state: &Arc<AppState>,
    document_id: &Id<Document>,
    signing_pubkey: &FixedBytes<PublicKey>,
) {
    // A count the store cannot answer fails open: the departure is announced,
    // and the session that remains re-enters the set with its next sample.
    let last = redis_ops::doc_session_close(&state.redis, document_id, signing_pubkey)
        .await
        .unwrap_or(true);
    if !last {
        return;
    }
    let _ = redis_ops::doc_presence_remove(&state.redis, document_id, signing_pubkey).await;
    let broadcast = StoredPayload::server_msg(&WsServerMsg::PeerLeft {
        document_id: *document_id,
        pub_key: *signing_pubkey,
    });
    let _ = redis_ops::doc_broadcast(&state.redis, document_id, &broadcast).await;
}

pub(crate) async fn handle_update(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    update: ambre_protocol::Update,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    handle_routed_update(state, conn, update, Posting::Edit, outbound_tx).await;
}

/// Whether an update adds a message, and who that message names. A new
/// message may wake devices of its channel; any other update never does
/// (`PUSH-012`, `PUSH-014`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Posting {
    /// An update that adds no message: an edit, a reaction, a record.
    Edit,
    /// A new message, with the members it names, `None` for nobody.
    Message(Option<ambre_core::PushRoute>),
}

/// As [`handle_update`], for an update the sender marked as a new message.
/// Once stored and broadcast, its channel's devices may be woken.
pub(crate) async fn handle_routed_update(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    update: ambre_protocol::Update,
    posting: Posting,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    let doc_id = update.public_data.document_id;
    if !conn.doc_subscriptions.contains(&doc_id) {
        refuse_delta(
            outbound_tx,
            &update,
            RefusalCode::Forbidden,
            "not subscribed",
        )
        .await;
        return;
    }

    // Cap the inline delta ciphertext before any signature check or durable
    // write. A CRDT delta is small; a large blob belongs on the media path. This
    // stops an authorized writer from pushing oversized deltas. Such deltas are
    // persisted durably (the index and the object store) and fanned out to
    // every subscriber. That is the same storage/cost abuse the media and
    // snapshot caps close, on the hot path.
    let cipher_len = update.ciphertext.len();
    if cipher_len > state.config.delta_max_size {
        let detail = format!(
            "delta ciphertext {} bytes exceeds max {}",
            cipher_len.get(),
            state.config.delta_max_size.get()
        );
        refuse_delta(outbound_tx, &update, RefusalCode::PayloadTooLarge, &detail).await;
        return;
    }

    // Reject a structurally valid but semantically meaningless delta (empty
    // ciphertext, zero clock) before any DB/Redis work. Cheap, and it keeps the
    // durable index and the per-author clock hash free of no-op entries.
    if let Err(e) = update.validate() {
        let detail = format!("invalid update: {e}");
        refuse_delta(outbound_tx, &update, RefusalCode::BadRequest, &detail).await;
        return;
    }

    // Re-validate membership on a short TTL (H8). The `Subscribe`-time check is
    // stale after a mid-session revoke, so a revoked member could otherwise keep
    // writing accepted, sequenced updates until they disconnect. On failure the
    // helper drops the subscription so subsequent messages are rejected without a
    // DB hit; tell this client its access was revoked.
    if !membership_still_valid(state, conn, doc_id).await {
        let detail = "document access revoked";
        refuse_delta(outbound_tx, &update, RefusalCode::Forbidden, detail).await;
        return;
    }

    // Enforce the write role (owner/editor). Every REST write path gates on the
    // same set. Without this the hot WS write path would let a `viewer` author
    // sequenced, persisted, broadcast deltas. A viewer is a legitimately invited
    // read-only member who holds the doc key and its own signing key. The
    // capability is cached at Subscribe and refreshed by `membership_still_valid`
    // above, so this is a map lookup, not a DB hit.
    if conn.doc_write.get(&doc_id) != Some(&DocWrite::Allowed) {
        let detail = "read-only role cannot write to this document";
        refuse_delta(outbound_tx, &update, RefusalCode::Forbidden, detail).await;
        return;
    }

    let author_pubkey = update.public_data.pub_key;
    // Bind the authored key to the session identity. The current model is one
    // signing key per user. That key is `users.signing_pubkey`, carried in the
    // token's `spk` claim, so a member may only author under their own key.
    // Without this a member could sign valid updates under unlimited
    // self-generated keys. Each key adds a field to the never-pruned
    // `doc:{id}:clocks` hash (unbounded Redis growth), and attributes edits to a
    // forged identity. Reject the mismatch before the signature check so the
    // clock hash only ever sees known keys.
    if author_pubkey != conn.signing_pubkey {
        let detail = "author key does not match session identity";
        refuse_delta(outbound_tx, &update, RefusalCode::Forbidden, detail).await;
        return;
    }
    if let Err(e) = verify_update_signature(&author_pubkey, &update) {
        let detail = format!("invalid signature: {e}");
        refuse_delta(outbound_tx, &update, RefusalCode::InvalidSignature, &detail).await;
        return;
    }

    // A delta adds to the bytes of the owner of its document, whoever writes
    // it. The refusal comes before the clock, so it takes no number
    // (`SRV-384`). With no cap, nothing is read (`SRV-385`).
    if let Err(e) = conn.stored_counts.admit(state, doc_id, cipher_len).await {
        let code = e.code();
        if e.is_infrastructure() {
            tracing::error!("storage cap read failed: {e}");
        }
        refuse_delta(outbound_tx, &update, code, "storage cap").await;
        return;
    }

    let clock = update.public_data.clock;

    // A delta sent behind a refused one waits for the author's answer: it
    // takes no clock and no sequence number (`SRV-169`). The author sends it
    // again after its answer, so dropping it loses nothing.
    if conn.clock_fences.holds(&doc_id) {
        tracing::debug!("[Server] fenced delta dropped doc={doc_id} clock={clock}");
        return;
    }

    let sequencing = crate::metrics::Sequencing::start();
    let seq =
        match redis_ops::verify_clock_and_assign_seq(&state.redis, &doc_id, &author_pubkey, clock)
            .await
        {
            Ok(s) => {
                tracing::debug!(
                    "[Server] seq assigned doc={doc_id} author={} clock={clock} seq={s}",
                    author_pubkey.to_hex()
                );
                s
            }
            Err(e) => {
                crate::metrics::RELAY
                    .deltas
                    .inc(crate::metrics::Delta::Refused);
                let answer = update_refusal(&update, &e);
                conn.clock_fences.raise_for(&answer);
                let _ = outbound_tx.send(StoredPayload::server_msg(&answer)).await;
                return;
            }
        };

    store_numbered(state, conn, update, seq, sequencing, outbound_tx).await;
    wake_devices(state, conn, &doc_id, posting);
}

/// Hands the push worker a new message of a channel, without waiting
/// (`PUSH-016`). A message lives in a segment or a thread; an update of
/// any other document, or one that adds no message, wakes nobody.
fn wake_devices(
    state: &AppState,
    conn: &WsConnectionState,
    doc_id: &Id<Document>,
    posting: Posting,
) {
    let Posting::Message(route) = posting else {
        return;
    };
    let Some((channel, kind)) = conn.doc_channels.get(doc_id) else {
        return;
    };
    if matches!(
        kind,
        ambre_core::ChannelDocumentKind::Segment | ambre_core::ChannelDocumentKind::Thread
    ) {
        state.push.enqueue(crate::push::FanOut {
            channel: *channel,
            sender: conn.user_id,
            route: route.map(ambre_core::PushRoute::bounded),
        });
    }
}

/// Stores delta `seq`, then sends it to the subscribers of its document.
///
/// A delete may begin after the clock script that numbered the delta. So the
/// relay reads the tombstone before the object, the row and the broadcast of
/// every delta. A delta without an inline home reads it again once its object
/// is put, before its row (`SRV-335`). A fenced delta takes no row and no
/// broadcast, and its author hears that the document is not found. A delete
/// that begins after the last read is left to the sweeps (`SRV-057`,
/// `SRV-273`).
pub(in crate::ws::handler) async fn store_numbered(
    state: &Arc<AppState>,
    conn: &WsConnectionState,
    update: ambre_protocol::Update,
    seq: ambre_core::Seq<ambre_core::Relay>,
    sequencing: crate::metrics::Sequencing,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    let doc_id = update.public_data.document_id;
    let clock = update.public_data.clock;
    let s3_key = crate::s3::format_s3_delta_key(&state.config.s3_env_prefix, &doc_id, seq);

    // Serialize the full sealed Update up front: it is both what we dead-letter on
    // an index-write failure and what we persist for verbatim replay below.
    // Encoding a just-decoded Update is effectively infallible. But a request-path
    // `.expect()` would panic the whole connection task on the off chance it
    // isn't. Log and abort just this update instead: the seq is already assigned,
    // so a reconnecting client refetches it from the durable index.
    let update_wire = match StoredPayload::seal(&update) {
        Ok(wire) => wire,
        Err(e) => {
            tracing::error!("postcard encode Update failed seq={seq}: {e}");
            return;
        }
    };

    if read_fence(state, &doc_id).await == redis_ops::DocumentFence::Gone {
        refuse_fenced(&update, outbound_tx).await;
        return;
    }

    // The index write is retried. A refused statement is most often the pool or
    // the register briefly unavailable. The number is already spent, so a write
    // given up on is a delta the index never names (`SRV-033`).
    tracing::debug!("[Server->Postgres] insert_update doc={doc_id} seq={seq} clock={clock}");
    let mut pauses = INDEX_WRITE_BACKOFF.iter();
    // The object goes to the store once, whatever the row attempts (`SRV-415`).
    let mut object = ObjectPut::Owed;
    let stored = loop {
        let stored = store_index_row(
            state,
            doc_id,
            &update,
            seq,
            &s3_key,
            &update_wire,
            &mut object,
        )
        .await;
        let Err(e) = &stored else { break stored };
        let Some(pause) = pauses.next() else {
            break stored;
        };
        tracing::warn!("insert_update refused seq={seq}, retrying: {e}");
        tokio::time::sleep(*pause).await;
    };
    match stored {
        Ok(Stored::Written) => {}
        Ok(Stored::Fenced) => {
            refuse_fenced(&update, outbound_tx).await;
            return;
        }
        Err(e) => {
            // The delta index (Postgres) is the ONLY thing `handle_request_missing`
            // reads to replay this seq. The clock was already consumed atomically in
            // Redis, so we cannot cleanly reject and let the client retry. A retry at
            // the same clock would fail CLOCK_MISMATCH. If we merely logged, a large
            // delta's object would exist but no index row would ever reference it.
            // That is an orphaned, unreplayable object: live subscribers get it
            // while a reconnecting client misses it forever. Dead-letter the full
            // wire so an operator can rebuild the index row (H1) instead of losing
            // it.
            tracing::error!("insert_update failed seq={seq}: {e}");
            tracing::debug!("insert_update failed doc={doc_id} seq={seq}");
            crate::metrics::failed(crate::metrics::Failure::IndexWrite);
            if let Err(dl) =
                redis_ops::push_dead_letter(&state.redis, &doc_id, seq, &s3_key, &update_wire).await
            {
                tracing::error!("dead-letter push failed seq={seq}: {dl}");
                crate::metrics::failed(crate::metrics::Failure::DeadLetter);
            }
        }
    }

    let broadcast = StoredPayload::server_msg(&WsServerMsg::Update { seq, update });
    tracing::debug!("[Server->RedisPubSub] broadcast Update doc={doc_id} seq={seq}");
    if let Err(e) = redis_ops::doc_broadcast(&state.redis, &doc_id, &broadcast).await {
        // A dropped broadcast only delays live delivery: subscribers replay the
        // missed seq via RequestMissing on reconnect, and the delta is already
        // persisted above. Still surface it rather than swallowing (H1).
        tracing::error!("doc_broadcast failed seq={seq}: {e}");
        tracing::debug!("doc_broadcast failed doc={doc_id} seq={seq}");
        crate::metrics::failed(crate::metrics::Failure::Broadcast);
    }
    sequencing.done();
    // A thread is subscribed only by those who hold it open. Every other
    // socket on its channel hears one signal that names the thread alone
    // (`SRV-161`, `SRV-162`).
    if let Some((channel, ambre_core::ChannelDocumentKind::Thread)) = conn.doc_channels.get(&doc_id)
        && let Err(e) = redis_ops::thread_activity(&state.redis, channel, &doc_id).await
    {
        tracing::error!(error = %e, "thread activity publish failed");
    }
    // The writer has the document open and holds every delta it covers, so it
    // is the one asked once the history passes the threshold (`SRV-038`).
    crate::compaction::ask_when_due(state, doc_id, seq, outbound_tx);
}

/// Reads the tombstone of `doc_id` on the write path. A store that does not
/// answer reads as open. The delta was numbered under a live document, so it
/// is stored. If a delete has begun, the sweeps remove it (`SRV-335`).
async fn read_fence(state: &AppState, doc_id: &Id<Document>) -> redis_ops::DocumentFence {
    match redis_ops::document_fence(&state.redis, doc_id).await {
        Ok(fence) => fence,
        Err(e) => {
            tracing::error!("tombstone read failed: {e}");
            redis_ops::DocumentFence::Open
        }
    }
}

/// Answers the author of a delta whose document a delete fenced after its
/// number was given: the refusal of a document being deleted (`SRV-017`).
async fn refuse_fenced(update: &ambre_protocol::Update, outbound_tx: &mpsc::Sender<StoredPayload>) {
    crate::metrics::RELAY
        .deltas
        .inc(crate::metrics::Delta::Refused);
    let gone = AppError::NotFound {
        resource: crate::error::Resource::Document,
    };
    let answer = update_refusal(update, &gone);
    let _ = outbound_tx.send(StoredPayload::server_msg(&answer)).await;
}

/// What became of the index write of one delta.
pub(in crate::ws::handler) enum Stored {
    /// The row names the delta: it holds the frame, or it names its object.
    Written,
    /// A delete fenced the document while the object was put: no row names
    /// the delta, and the second sweep removes its object (`SRV-335`).
    Fenced,
}

/// Where the object of a delta stands across the attempts of its index row.
/// A retry of the row puts no object a second time (`SRV-415`, audit `W618`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::ws::handler) enum ObjectPut {
    /// No attempt has put the object yet.
    Owed,
    /// The store holds the object.
    Landed,
    /// The store refused it, so the frame goes to the row.
    Refused,
}

/// The pauses between the attempts of an index write: three retries, a third
/// of a second in all. That bounds how long one delta holds its connection.
const INDEX_WRITE_BACKOFF: [Duration; 3] = [
    Duration::from_millis(20),
    Duration::from_millis(80),
    Duration::from_millis(240),
];

/// Writes the index row of delta `seq`. A small delta lives in its row, in the
/// same write as the row, and takes no other path (`SRV-148`). A large one, or
/// one that meets a full inline tail, keeps an object of its own (`SRV-149`,
/// `SRV-150`). The object is written before the row names it, so the relay
/// acknowledges no delta that only the ephemeral store holds (`SRV-307`). A
/// store that refuses the object leaves the frame in the row (`SRV-034`).
/// Both inserts ignore a row already written, so a retry never doubles one.
///
/// The put may last the wait of the budget register, so the tombstone is read
/// again after it, before the row (`SRV-335`). `object` carries the put of an
/// earlier attempt, so a retry of the row puts nothing again (`SRV-415`).
pub(in crate::ws::handler) async fn store_index_row(
    state: &Arc<AppState>,
    doc_id: Id<Document>,
    update: &ambre_protocol::Update,
    seq: ambre_core::Seq<ambre_core::Relay>,
    s3_key: &ambre_core::ObjectKey,
    wire: &StoredPayload,
    object: &mut ObjectPut,
) -> Result<Stored, AppError> {
    let author = &update.public_data.pub_key;
    let snapshot_id = &update.public_data.snapshot_id;
    let clock = update.public_data.clock;
    if ambre_core::Count::<ambre_core::Octets>::of(wire.len())
        < crate::hot_tail::INLINE_DELTA_MAX_SIZE
    {
        let key = db::NewUpdate {
            document_id: &doc_id,
            author_pubkey: author,
            snapshot_id,
            clock,
            seq,
        };
        let inline =
            db::insert_inline_update(&state.db, &key, wire, crate::hot_tail::INLINE_CAP).await?;
        match inline {
            db::InlineInsert::Stored { deltas, bytes } => {
                if crate::hot_tail::past_watermark(deltas, bytes) {
                    crate::hot_tail::spawn_move(state, doc_id);
                }
                return Ok(Stored::Written);
            }
            db::InlineInsert::Full => crate::hot_tail::spawn_move(state, doc_id),
        }
    }
    if *object == ObjectPut::Owed {
        *object = match crate::s3::put_delta_object(state, s3_key, wire).await {
            Ok(()) => ObjectPut::Landed,
            Err(e) => {
                tracing::error!("delta object put failed seq={seq}: {e}");
                tracing::debug!("delta object put failed doc={doc_id} seq={seq}");
                crate::metrics::failed(crate::metrics::Failure::ObjectPut);
                ObjectPut::Refused
            }
        };
    }
    if read_fence(state, &doc_id).await == redis_ops::DocumentFence::Gone {
        return Ok(Stored::Fenced);
    }
    let size = ambre_core::Count::<ambre_core::Octets>::of(wire.len());
    db::insert_update(
        &state.db,
        &db::NewUpdate {
            document_id: &doc_id,
            author_pubkey: author,
            snapshot_id,
            clock,
            seq,
        },
        s3_key,
        size,
    )
    .await?;
    if *object == ObjectPut::Refused {
        // The object does not exist, so the row must not name it. Postgres is
        // durable where Redis is not, so the frame goes there.
        // `false` means the row already holds the frame: an earlier attempt of
        // this same write attached it.
        let _: bool = db::attach_wire(&state.db, &doc_id, seq, wire).await?;
    }
    Ok(Stored::Written)
}

pub(crate) async fn handle_ephemeral(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    eph: ambre_protocol::Ephemeral,
) {
    let doc_id = eph.public_data.document_id;
    if !conn.doc_subscriptions.contains(&doc_id) {
        return;
    }

    // Cap the ephemeral ciphertext before any broadcast or Redis write. A presence
    // blob is tiny. This mirrors the `handle_update` delta cap for the
    // fire-and-forget path. An oversized ephemeral cannot be fanned out to every
    // subscriber and stored in the presence hash. Fire-and-forget: drop silently.
    if eph.ciphertext.len() > state.config.ephemeral_max_size {
        return;
    }

    // Reject a structurally valid but meaningless presence blob (empty ciphertext,
    // zero counter) before broadcasting or writing the presence hash. Fire-and-
    // forget, so drop silently like the other ephemeral rejections.
    if eph.validate().is_err() {
        return;
    }

    // Re-check membership on the same short TTL as `handle_update` (H8): a member
    // revoked mid-session must stop broadcasting presence too, not only sequenced
    // updates. Fire-and-forget, so a failed recheck just drops silently.
    if !membership_still_valid(state, conn, doc_id).await {
        return;
    }

    // Check the ephemeral author key against the session identity, like the
    // `handle_update` check. The presence hash `doc:{id}:presence` is indexed by
    // `pub_key_hex` and each field self-expires via per-field `HEXPIRE`. Suppose
    // a member could use any key. They could then attribute a cursor to another
    // member's identity, overwrite that member's presence entry, and add
    // unlimited fields to the presence hash. Each user has one signing key (`spk`
    // claim), so a member may only send presence under their own key. Ephemerals
    // are fire-and-forget (the client expects no reply here), so drop a mismatch
    // silently without an error message.
    if eph.public_data.pub_key != conn.signing_pubkey {
        return;
    }

    // Verify the envelope signature, like `handle_update`. The relay must not
    // broadcast (or record in the presence hash) a ciphertext the author key did
    // not actually sign. An unsigned blob would be rejected by every recipient on
    // open. Fire-and-forget: a bad signature is dropped silently.
    if verify_ephemeral_signature(&eph.public_data.pub_key, &eph).is_err() {
        return;
    }

    // A refused write is not broadcast either: a document that owes a rotation
    // carries no presence sealed under a key a departed member holds (`SRV-123`).
    if redis_ops::doc_presence_update(
        &state.redis,
        &doc_id,
        &eph.public_data.pub_key,
        &eph.ciphertext,
        TimeSpan::<Sec>::new(15),
    )
    .await
    .is_err()
    {
        return;
    }

    let broadcast = StoredPayload::server_msg(&WsServerMsg::Ephemeral(eph));
    let _ = redis_ops::doc_broadcast(&state.redis, &doc_id, &broadcast).await;
}
