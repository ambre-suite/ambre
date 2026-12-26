//! A close creates the successor of a segment, and an amendments document is
//! created and then registered. A thread is created under a receipt that the
//! pinned link key signs. A request that lost its race deletes what it
//! created.

use super::*;

/// Inputs for [`close_segment_task`], gathered from `SyncState` before
/// spawning.
pub(crate) struct SegmentCloseParams {
    pub channel_id: Id<Channel>,
    pub closing: Id<Segment>,
    pub successor: Id<Segment>,
    /// The current key of the channel's `meta`, which opens every document
    /// of the channel.
    pub meta_key: DocumentKey,
    /// This user, who creates the successor.
    pub author: Author,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub own: OwnKeys,
}

/// Close the active segment of a channel (the Murmure segments spec).
/// Create the successor under the key of `meta`, then ask the relay to close
/// into it. Returns the relay's answer: the active segment after the close,
/// and whether it is this successor.
///
/// A close that lost its race deletes the successor it created, which no
/// channel lists (`SYNC-163`). A failed request deletes nothing: the relay
/// may have registered the successor before the answer was lost.
pub(crate) async fn close_segment_task<H: ShareHttp>(
    http: &H,
    p: SegmentCloseParams,
) -> Result<http::ClosedSegmentResponse, http::HttpError> {
    let base = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base);
    let successor = p.successor.document_id();
    let crate::sharing::Creation {
        doc_key_enc,
        entry,
        seal,
    } = creation(successor, &p.meta_key, &p.own, &p.author)?;
    let body = http::CreateDocumentRequest {
        doc_type: ambre_core::DocType::Murmure,
        name_enc: None,
        doc_key_enc,
        document_id: Some(successor),
        entry: Some(entry),
        seal: Some(seal),
        space: ambre_core::DocumentScope::Personal,
        draft: ambre_core::Draft::Whole,
    };
    http.post_json::<_, http::CreateDocumentResponse>(&base.route("/documents"), &body)
        .await?;
    let body = http::CloseSegmentRequest {
        closing: p.closing,
        successor: p.successor,
    };
    let url = base.route(format!("/channels/{}/segments", p.channel_id));
    let closed = http
        .post_json::<_, http::ClosedSegmentResponse>(&url, &body)
        .await?;
    if closed.created == ambre_core::Creation::Existing {
        let url = base.route(format!("/documents/{successor}"));
        if let Err(e) = http.delete(&url, &()).await {
            crate::log::warning!("[Sync] the successor of a lost close stays on the relay: {e}");
        }
    }
    Ok(closed)
}

/// Inputs for [`amendments_task`], gathered from `SyncState` before
/// spawning.
pub(crate) struct AmendmentsParams {
    pub channel_id: Id<Channel>,
    pub segment: Id<Segment>,
    pub amendments: Id<Document>,
    /// The current key of the channel's `meta`, which opens every document
    /// of the channel.
    pub meta_key: DocumentKey,
    /// This user, who creates the document.
    pub author: Author,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    pub own: OwnKeys,
}

/// Create the amendments document of a locked segment under the key of
/// `meta`, then register it for the segment (`SRV-201`). Returns the
/// document the relay holds for the segment.
///
/// A registration that lost its race deletes the document it created
/// (`SYNC-166`). A failed request deletes nothing, as at a close.
pub(crate) async fn amendments_task<H: ShareHttp>(
    http: &H,
    p: AmendmentsParams,
) -> Result<Id<Document>, http::HttpError> {
    let base = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base);
    let crate::sharing::Creation {
        doc_key_enc,
        entry,
        seal,
    } = creation(p.amendments, &p.meta_key, &p.own, &p.author)?;
    let body = http::CreateDocumentRequest {
        doc_type: ambre_core::DocType::Murmure,
        name_enc: None,
        doc_key_enc,
        document_id: Some(p.amendments),
        entry: Some(entry),
        seal: Some(seal),
        space: ambre_core::DocumentScope::Personal,
        draft: ambre_core::Draft::Whole,
    };
    http.post_json::<_, http::CreateDocumentResponse>(&base.route("/documents"), &body)
        .await?;
    let body = http::RegisterAmendmentsRequest {
        amendments: p.amendments,
    };
    let url = base.route(format!(
        "/channels/{}/segments/{}/amendments",
        p.channel_id, p.segment
    ));
    let linked = http
        .post_json::<_, http::AmendmentsResponse>(&url, &body)
        .await?;
    if linked.created == ambre_core::Creation::Existing {
        let url = base.route(format!("/documents/{}", p.amendments));
        if let Err(e) = http.delete(&url, &()).await {
            crate::log::warning!(
                "[Sync] the amendments of a lost registration stay on the relay: {e}"
            );
        }
    }
    Ok(linked.amendments)
}

/// Inputs for [`thread_task`], gathered from `SyncState` before spawning.
pub(crate) struct ThreadParams {
    pub channel_id: Id<Channel>,
    pub root: Id<Message>,
    pub thread: Id<Document>,
    pub step: ThreadStep,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
}

/// What [`thread_task`] asks the relay before it reads the link.
#[expect(
    clippy::large_enum_variant,
    reason = "a task holds one step, moved once, so a box would only add an allocation"
)]
pub(crate) enum ThreadStep {
    /// Create the thread document, then register it for the root
    /// (`SRV-213`).
    Create {
        /// The current key of the channel's `meta`, which opens every
        /// document of the channel.
        meta_key: DocumentKey,
        /// This user, who creates the document.
        author: Author,
        own: OwnKeys,
    },
    /// Ask the receipt of the link the relay holds for the root, and create
    /// nothing (`SYNC-334`). The worker asks only when no receipt of the root
    /// counts ([`fresh_needed`]). One task serves both, so the worker holds
    /// one copy of the path that reads a link.
    Held,
}

/// Whether a root that holds `receipts` for `thread` needs a fresh receipt:
/// none of them counts under the pinned link key (`SYNC-334`).
pub(crate) fn fresh_needed(
    channel_id: Id<Channel>,
    thread: Id<Document>,
    receipts: &[ambre_bus::LinkReceipt],
) -> bool {
    !crate::erasure::linked(channel_id, thread, receipts)
}

/// Create the thread document of a root under the key of `meta`, then
/// register it for the root (`SRV-213`). Returns the document the relay
/// holds for the root, with the relay's receipt of that link (`SRV-363`).
/// [`ThreadStep::Held`] creates nothing and asks that receipt alone
/// (`SYNC-334`).
///
/// A registration that lost its race deletes the document it created
/// (`SYNC-169`). A failed request deletes nothing, as for amendments.
///
/// # Errors
/// [`ambre_core::LocalFailure::UnexpectedAnswer`] when the answer carries no
/// receipt that the pinned link key signed over that channel and that thread
/// (`SYNC-332`). The root then names no thread a relay could hide. The error
/// of each request otherwise.
pub(crate) async fn thread_task<H: ShareHttp>(
    http: &H,
    p: ThreadParams,
) -> Result<(Id<Document>, Option<FixedBytes<Signature>>), http::HttpError> {
    let base = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base);
    let route = match &p.step {
        ThreadStep::Create {
            meta_key,
            author,
            own,
        } => {
            let crate::sharing::Creation {
                doc_key_enc,
                entry,
                seal,
            } = creation(p.thread, meta_key, own, author)?;
            let body = http::CreateDocumentRequest {
                doc_type: ambre_core::DocType::Murmure,
                name_enc: None,
                doc_key_enc,
                document_id: Some(p.thread),
                entry: Some(entry),
                seal: Some(seal),
                space: ambre_core::DocumentScope::Personal,
                draft: ambre_core::Draft::Whole,
            };
            http.post_json::<_, http::CreateDocumentResponse>(&base.route("/documents"), &body)
                .await?;
            "threads"
        }
        ThreadStep::Held => "threads/receipt",
    };
    let body = http::RegisterThreadRequest {
        root: p.root,
        thread: p.thread,
    };
    let url = base.route(format!("/channels/{}/{route}", p.channel_id));
    let linked = http
        .post_json::<_, http::ThreadResponse>(&url, &body)
        .await?;
    let created = matches!(p.step, ThreadStep::Create { .. });
    if created && linked.created == ambre_core::Creation::Existing {
        let url = base.route(format!("/documents/{}", p.thread));
        if let Err(e) = http.delete(&url, &()).await {
            crate::log::warning!(
                "[Sync] the thread of a lost registration stays on the relay: {e}"
            );
        }
    }
    // A link with no receipt that counts is a thread the relay could hide
    // and get erased, so the root never names it (`SYNC-332`).
    let proven = linked.receipt.filter(|signature| {
        let receipt = ambre_bus::LinkReceipt {
            thread: linked.thread,
            signature: *signature,
        };
        crate::erasure::linked(p.channel_id, linked.thread, &[receipt])
    });
    let Some(receipt) = proven else {
        crate::log::warning!("[Sync] the relay linked a thread under no receipt that counts");
        return Err(http::HttpError::Local(
            ambre_core::LocalFailure::UnexpectedAnswer,
        ));
    };
    Ok((linked.thread, Some(receipt)))
}
