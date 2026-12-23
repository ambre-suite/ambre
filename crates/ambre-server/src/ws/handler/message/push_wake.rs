// ambre-server/src/ws/handler/message/push_wake.rs
//! Whether an update adds a message, and the devices of its channel that a
//! new message may wake (`PUSH-012`, `PUSH-014`, `PUSH-016`).

use super::*;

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

/// Hands the push worker a new message of a channel, without waiting
/// (`PUSH-016`). A message lives in a segment or a thread; an update of
/// any other document, or one that adds no message, wakes nobody.
pub(super) fn wake_devices(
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

/// An update the sender did not mark as a new message: it wakes nobody.
pub(crate) async fn handle_update(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    update: ambre_protocol::Update,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    handle_routed_update(state, conn, update, Posting::Edit, outbound_tx).await;
}
