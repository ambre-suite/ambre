use super::*;

/// Publishes a message to the Redis PubSub topic for the given document.
///
/// All active subscribers (across Axum instances) receive the message. Every
/// broadcast of the relay goes out on a sharded channel, in the slot of its
/// topic (`SRV-254`).
pub async fn doc_broadcast(
    redis: &Client,
    document_id: &Id<Document>,
    payload: &StoredPayload,
) -> Result<(), AppError> {
    let channel = crate::ws::Topic::document(document_id);
    // The payload is binary (encrypted ciphertext). rustis serializes a raw
    // `&[u8]` as a sequence of integers (a serde limitation) and panics. Wrap it
    // in `RefBulkString` so it is sent as a single RESP bulk string.
    redis
        .spublish(channel.as_str(), RefBulkString::new(payload.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("doc broadcast", e)))?;
    Ok(())
}

/// Publishes a message to a user's personal PubSub topic (`user:{id}`).
///
/// Reaches every live connection of that user, whatever documents they have
/// open. Used for server-initiated, non-document-scoped pushes such as
/// `DocumentShared` on a fresh invite.
pub async fn user_broadcast(
    redis: &Client,
    user_id: &Id<User>,
    payload: &StoredPayload,
) -> Result<(), AppError> {
    let channel = crate::ws::Topic::user(user_id);
    redis
        .spublish(channel.as_str(), RefBulkString::new(payload.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("user broadcast", e)))?;
    Ok(())
}

/// Tells every socket of `session` that the session ended (`SRV-467`). The
/// payload is empty: the topic says it all, and no socket forwards it.
/// Best-effort: a socket that missed it reads the end at its next sweep.
pub async fn session_ended(redis: &Client, session: &Id<Session>) {
    let topic = crate::ws::Topic::session(session);
    let sent: Result<(), _> = redis
        .spublish(topic.as_str(), RefBulkString::new(&[]))
        .await
        .map(|_: usize| ());
    if let Err(e) = sent {
        let e = crate::error::FaultText::of("session end", e);
        tracing::warn!("a session end was not published: {e}");
    }
}

/// Tells every connection subscribed to a document that its members changed
/// (`SRV-177`). The message names the document alone, which the topic already
/// names. Best-effort, like every broadcast: the member rows stay the source of
/// truth, and a client reads them again at its next open.
pub async fn members_changed(redis: &Client, document_id: &Id<Document>) {
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::MembersChanged {
            document_id: *document_id,
        },
    );
    let _ = doc_broadcast(redis, document_id, &msg).await;
}

/// Tells every socket watching a document of `channel_id` that its thread
/// `thread` took a delta (`SRV-161`). The signal names the thread alone, which
/// the relay already routes on (`SRV-162`). Best-effort: a client that missed
/// it counts the delta at the next one, or reads it when it opens the thread.
pub async fn thread_activity(
    redis: &Client,
    channel_id: &Id<Channel>,
    thread: &Id<Document>,
) -> Result<(), AppError> {
    let msg = StoredPayload::server_msg(&ambre_protocol::ws::WsServerMsg::ThreadActivity {
        document_id: *thread,
    });
    let topic = crate::ws::Topic::channel(channel_id);
    redis
        .spublish(topic.as_str(), RefBulkString::new(msg.expose_bytes()))
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("thread activity", e)))?;
    Ok(())
}

/// Publishes one signal of a call on its topic: a join, a leave or a wrap (`SRV-049`).
/// Best-effort, as the fan-out of the document plane: a socket that misses a join reads it
/// in the roster of its own admission.
pub async fn call_signal(
    redis: &Client,
    call: &Id<ambre_core::id::Call>,
    msg: &ambre_protocol::signaling::CallServerMsg,
) -> Result<(), AppError> {
    let frame = StoredPayload::seal(msg).map_err(|e| AppError::Internal(format!("{e}")))?;
    redis
        .spublish(
            crate::ws::Topic::call(call).as_str(),
            RefBulkString::new(frame.expose_bytes()),
        )
        .await
        .map_err(|e| AppError::Redis(crate::error::FaultText::of("call signal", e)))?;
    Ok(())
}
