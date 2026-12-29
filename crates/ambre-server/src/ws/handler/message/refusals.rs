// ambre-server/src/ws/handler/message/refusals.rs
//! What the relay answers to a wire message it refuses (`SRV-183`,
//! `SRV-185`), and to a delta a delete fenced (`SRV-017`).

use super::handlers::update_refusal;
use super::*;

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
pub(super) async fn refuse_delta(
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

/// Refuses a delta through a fault of the relay, which its author answers by
/// sending it again. Until then the socket drops what left after it, which
/// would land ahead of it (`SRV-186`, `SRV-169`). So a delta behind the first
/// one is dropped here too: the answer to it would move the fence.
pub(super) async fn fail_delta(
    conn: &mut WsConnectionState,
    outbound_tx: &mpsc::Sender<StoredPayload>,
    update: &ambre_protocol::Update,
    detail: &str,
) {
    if conn.clock_fences.holds(&update.public_data.document_id) {
        return;
    }
    conn.clock_fences
        .raise_for(&delta_refusal(update, RefusalCode::InternalError));
    refuse_delta(outbound_tx, update, RefusalCode::InternalError, detail).await;
}

/// Answers the author of a delta whose document a delete fenced after its
/// number was given: the refusal of a document being deleted (`SRV-017`).
pub(super) async fn refuse_fenced(
    update: &ambre_protocol::Update,
    outbound_tx: &mpsc::Sender<StoredPayload>,
) {
    crate::metrics::RELAY
        .deltas
        .inc(crate::metrics::Delta::Refused);
    let gone = AppError::NotFound {
        resource: crate::error::Resource::Document,
    };
    let answer = update_refusal(update, &gone);
    let _ = outbound_tx.send(StoredPayload::server_msg(&answer)).await;
}
