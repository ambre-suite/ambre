//! A client sends `RequestMissing` with the last sequence number it holds.
//! The relay answers with pages of every delta past it.

use super::*;

pub(crate) async fn handle_request_missing(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    document_id: Id<Document>,
    after_seq: ambre_protocol::messages::Seq<ambre_protocol::messages::Relay>,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    if !conn.doc_subscriptions.contains(&document_id) {
        return;
    }

    // Throttle replays (M-amp): one full paged replay per reconnect is legitimate,
    // but an unthrottled `RequestMissing{after_seq:0}` is an O(history) S3-read
    // amplification. Drop calls that arrive within REPLAY_MIN_INTERVAL of the last
    // served replay for this document.
    if let Some(last) = conn.last_replay_at.get(&document_id)
        && last.elapsed() < REPLAY_MIN_INTERVAL
    {
        return;
    }
    conn.last_replay_at.insert(document_id, Instant::now());

    // Re-check membership on the short TTL (H8): a member revoked mid-session must
    // not be able to keep pulling the full history down from storage.
    if membership_still_valid(state, conn, document_id).await != Membership::Held {
        return;
    }

    // Load the still-pending (not-yet-flushed) deltas ONCE as a `seq -> wire` map.
    // Each replayed seq is resolved from S3 first, and falls back to this map. The
    // old per-seq lookup issued a full `LRANGE` of the whole pending list for
    // every missed seq inside the concurrent fan-out. That is O(N^2) on the
    // pre-flush window. A single load makes the fallback a map lookup.
    let pending = match redis_ops::get_pending_deltas_map(&state.redis, &document_id).await {
        Ok(m) => m,
        Err(e) => {
            tracing::error!(error = %e, "replay: pending map load failed");
            HashMap::new()
        }
    };

    // Page through the durable delta index in bounded chunks, emitting one
    // `MissingUpdates` per page. A single hard-capped batch silently truncated a
    // client more than PAGE_SIZE deltas behind. The client applies the batch and
    // declares itself hydrated, never re-requesting the tail. Paging replays the
    // full history in order across several messages instead.
    const PAGE_SIZE: ambre_core::Bounded<db::QueryLimit> =
        ambre_core::Bounded::<db::QueryLimit>::MAX;
    let mut cursor = after_seq;
    let mut first_page = true;
    let mut batches = crate::hot_tail::BatchCache::default();
    loop {
        let updates = match db::get_updates_after(&state.db, &document_id, cursor, PAGE_SIZE).await
        {
            Ok(u) => u,
            Err(e) => {
                // An accepted request is always answered (`SRV-040`). The pages
                // already sent stand, and the stop names the last delta they
                // delivered, so the client asks again from there (`SRV-184`).
                tracing::error!(error = %e, "failed to get updates after seq");
                let msg = StoredPayload::server_msg(&WsServerMsg::ReplayStopped {
                    document_id,
                    after_seq: cursor,
                });
                let _ = outbound_tx.send(msg).await;
                return;
            }
        };
        if updates.is_empty() {
            // Nothing left to replay. A later page simply stops here. But an
            // EMPTY first page must still be answered: that is the common
            // F5-on-an-existing-document case, where the client's snapshot
            // already covers every delta. The client gates its
            // hydration-complete signal on receiving a `MissingUpdates`, so
            // silence here leaves its loading overlay spinning forever. Send
            // an empty page to release it.
            if first_page {
                let msg = StoredPayload::server_msg(&WsServerMsg::MissingUpdates {
                    document_id,
                    updates: Vec::new(),
                });
                let _ = outbound_tx.send(msg).await;
            }
            break;
        }
        first_page = false;
        let page_len = updates.len();
        // Rows are ordered by seq; the last one is this page's high-water mark
        // and the cursor for the next page. The page is not empty, checked above.
        let Some(next_cursor) = updates.last().map(|u| u.seq) else {
            return;
        };

        // Rehydrate each indexed delta into the full sealed Update the client
        // needs to decrypt and verify. A small delta's bytes are in its row,
        // and a moved one's in a batch object, fetched once (`SRV-155`). A large
        // one's are in its own object. A delta that an older relay queued is in
        // the pending map until the flush writes its object. A delta we cannot locate or decode ends the replay at that seq,
        // and the caller is told (`SRV-041`). A page with a hole in it is never
        // sent.
        //
        // The fetches run CONCURRENTLY. A full replay (no snapshot upload yet)
        // pulls every delta since genesis. A sequential `.await` per object
        // turned the open into N serial S3 round-trips.
        batches.load(state, &updates).await;
        let pending = &pending;
        let held = &batches;
        let fetches = updates.into_iter().map(|row| {
            let seq = row.seq;
            async move {
                let wire = match (row.wire, row.batch_key, row.s3_key) {
                    (Some(wire), _, _) => Some(wire),
                    (None, Some(key), _) => held.frame(&key, row.seq),
                    (None, None, Some(key)) => {
                        match crate::s3::fetch_object(&state.s3, &state.s3_bucket, &key).await {
                            Ok(Some(bytes)) => Some(bytes),
                            Ok(None) => pending.get(&seq).cloned(),
                            Err(e) => {
                                tracing::error!(seq = seq.get(), error = %e, "replay: S3 fetch failed");
                                pending.get(&seq).cloned()
                            }
                        }
                    }
                    (None, None, None) => None,
                };
                let Some(wire) = wire else {
                    tracing::error!(
                        seq = seq.get(),
                        "replay: delta not found in its row, its batch, S3 or pending"
                    );
                    return (seq, None);
                };
                match wire.open::<ambre_protocol::Update>() {
                    Ok(update) => (seq, Some(ambre_protocol::SeqUpdate { seq, update })),
                    Err(e) => {
                        tracing::error!(seq = seq.get(), error = %e, "replay: Update decode failed");
                        (seq, None)
                    }
                }
            }
        });

        let fetched = futures_util::future::join_all(fetches).await;
        let (seq_updates, unreadable) = contiguous_prefix(fetched);
        // The last delta this page delivers, or the cursor it started past.
        let delivered = seq_updates.last().map_or(cursor, |u| u.seq);

        let msg = StoredPayload::server_msg(&WsServerMsg::MissingUpdates {
            document_id,
            updates: seq_updates,
        });
        if outbound_tx.send(msg).await.is_err() {
            return;
        }
        if let Some(seq) = unreadable {
            tracing::warn!(
                seq = seq.get(),
                "replay stopped at a delta it could not read"
            );
            let msg = StoredPayload::server_msg(&WsServerMsg::ReplayStopped {
                document_id,
                after_seq: delivered,
            });
            let _ = outbound_tx.send(msg).await;
            return;
        }

        // A short page means the index is exhausted.
        if u32::try_from(page_len).is_ok_and(|len| len < PAGE_SIZE.get()) {
            break;
        }
        cursor = next_cursor;
        batches.forget_through(cursor);
    }
    crate::compaction::ask_to_replace(state, document_id, conn.user_id, after_seq, outbound_tx)
        .await;
}
