// ambre-sync/src/fold.rs
// ============================================================================
// The fold of the amendments of a final segment, on the Sync side (the Murmure
// segments spec). The Logic thread asks for the lease and hands over the fold
// snapshot; this worker speaks to the relay, which arbitrates both acts
// (`SRV-204`, `SRV-207`).
// ============================================================================

use super::*;
use ambre_bus::{FoldAnswer, Relay, Seq};

use crate::updates::{SnapshotUpload, upload_snapshot};

/// Ask the relay for the fold lease of `segment`.
pub(crate) async fn take_fold_lease(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
    channel_id: Id<Channel>,
    segment: Id<Segment>,
) -> Result<FoldAnswer, http::HttpError> {
    let url = base.route(format!(
        "/channels/{channel_id}/segments/{segment}/fold-lease"
    ));
    let answer: http::FoldLeaseResponse =
        http::post_json_auth_via(transport, &url, &http::EmptyBody {}, auth).await?;
    Ok(match answer.lease {
        Some(granted) => FoldAnswer::Granted {
            lease: granted.lease_id,
            horizon: granted.horizon,
            amendments: granted.amendments,
            amendments_seq: granted.amendments_seq,
            expires_in: granted.expires_in,
        },
        None => FoldAnswer::Deferred {
            retry_in: answer.retry_in,
        },
    })
}

/// The lease a fold commits under, and how far it reaches into the
/// amendments.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FoldReach {
    pub lease: Id<Lease>,
    pub amendments_seq: Seq<Relay>,
}

/// Upload the fold snapshot of `segment`, then commit it under the lease of
/// `reach` (`SRV-207`).
pub(crate) async fn commit_fold(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
    channel_id: Id<Channel>,
    segment: Id<Segment>,
    reach: FoldReach,
    upload: SnapshotUpload,
) -> Result<(), http::HttpError> {
    let snapshot_id = upload_snapshot(transport, auth, base, upload).await?;
    let url = base.route(format!("/channels/{channel_id}/segments/{segment}/fold"));
    let body = http::FoldSegmentRequest {
        lease_id: reach.lease,
        snapshot_id,
        amendments_seq: reach.amendments_seq,
    };
    http::send_json_auth_via(transport, http::Method::Post, &url, &body, auth).await?;
    Ok(())
}

impl SyncState {
    /// Ask the relay for the fold lease of `segment`.
    pub(crate) fn handle_take_fold_lease(&self, channel_id: Id<Channel>, segment: Id<Segment>) {
        let Some(tx) = self.event_tx.clone() else {
            return self.fold_failed(
                channel_id,
                segment,
                &http::Failed::local(ambre_core::LocalFailure::NoRelay),
            );
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let result = take_fold_lease(&http::Fetch, &auth, &base, channel_id, segment).await;
            let _ = tx.send(SyncEvent::FoldLeaseAnswered {
                channel_id,
                segment,
                result,
            });
        });
    }

    /// Seal `payload` as the fold snapshot of `segment` up to `horizon`,
    /// upload it and commit it under `lease`. The segment is final, so no
    /// edit of this client is pending on it.
    pub(crate) fn handle_fold_segment(
        &self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        reach: FoldReach,
        horizon: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) {
        let document_id = segment.document_id();
        let upload = match self.snapshot_upload(document_id, payload, horizon) {
            Ok(upload) => upload,
            Err(message) => return self.fold_failed(channel_id, segment, &message),
        };
        let Some(tx) = self.event_tx.clone() else {
            return self.fold_failed(
                channel_id,
                segment,
                &http::Failed::local(ambre_core::LocalFailure::NoRelay),
            );
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let result = commit_fold(
                &http::Fetch,
                &auth,
                &base,
                channel_id,
                segment,
                reach,
                upload,
            )
            .await;
            let _ = tx.send(SyncEvent::SegmentFolded {
                channel_id,
                segment,
                result,
            });
        });
    }

    /// Tell the Logic thread a fold lease request or a fold commit of
    /// `segment` failed.
    pub(crate) fn fold_failed(
        &self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        error: &dyn http::Reported,
    ) {
        crate::log::warning!("[Sync] fold of {segment} failed: {error}");
        self.send_to_logic(LogicEvent::SegmentFoldFailed {
            channel_id,
            segment,
            failure: error.failure(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::scripted::{Scripted, session};
    use crate::updates::{Vouch, send_vouch};
    use ambre_core::{Ms, TimeSpan};

    /// `SYNC-186`: with no relay, a fold lease request and a fold of a
    /// segment not open each answer the fold's failure at once.
    #[test]
    fn a_fold_with_no_relay_answers_its_failure_at_once() {
        let (sink, rx) = crate::LogicSink::channel();
        let state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let (channel_id, segment) = (Id::<Channel>::mint(), Id::<Segment>::mint());
        state.handle_take_fold_lease(channel_id, segment);
        let reach = FoldReach {
            lease: Id::<Lease>::mint(),
            amendments_seq: Seq::<Relay>::new(1),
        };
        let payload = ambre_core::Payload::new(b"s".to_vec());
        state.handle_fold_segment(channel_id, segment, reach, Seq::<Relay>::new(1), &payload);
        let failed: Vec<_> = rx
            .try_iter()
            .filter_map(|event| match event {
                LogicEvent::SegmentFoldFailed {
                    segment: failed, ..
                } => Some(failed),
                _ => None,
            })
            .collect();
        assert_eq!(failed, [segment, segment]);
    }

    const BASE: &str = "https://relay.test";

    /// The root the calls under test reach, under [`BASE`].
    fn root() -> crate::http::Url<crate::http::ApiRoot> {
        crate::http::Url::<crate::http::ApiRoot>::of(
            crate::http::UrlScheme::Https,
            &crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
        )
    }

    /// A sealed snapshot of `document_id` covering the deltas up to `horizon`.
    fn upload(document_id: Id<Document>, horizon: Seq<Relay>) -> SnapshotUpload {
        let key = DocumentKey::generate();
        let sk = MasterSeed::generate().derive_signing_key();
        let public_data = SnapshotPublicData {
            document_id,
            pub_key: ambre_core::FixedBytes::from_array(sk.verifying_key().to_bytes()),
            key_id: key.id(),
            snapshot_id: Id::<Snapshot>::mint(),
            covered_seq: horizon,
            parent_snapshot_proof: None,
            parent_snapshot_update_clocks: Vec::new(),
        };
        SnapshotUpload {
            document_id,
            author_pubkey: ambre_core::FixedBytes::from_array(sk.verifying_key().to_bytes()),
            draft: pipeline::SnapshotDraft::new(
                ambre_core::Payload::new(b"fold".to_vec()),
                public_data,
                key.clone(),
                sk.clone(),
            )
            .expect("seal"),
            own_word: crate::updates::OwnWord::Given,
        }
    }

    /// The relay's answer reads as a lease naming the amendments, or as a
    /// deferral (the Murmure segments spec).
    #[tokio::test]
    async fn a_fold_lease_request_reads_the_grant_or_the_deferral() {
        let (channel, segment) = (Id::<Channel>::mint(), Id::<Segment>::mint());
        let (lease, amendments) = (Id::<Lease>::mint(), Id::<Document>::mint());
        let transport = Scripted::new([
            Ok((
                200,
                serde_json::json!({
                    "lease": {
                        "lease_id": lease.to_string(),
                        "horizon": 41,
                        "amendments": amendments.to_string(),
                        "amendments_seq": 7,
                        "expires_in": 30_000,
                    },
                    "retry_in": 0,
                }),
            )),
            Ok((
                200,
                serde_json::json!({ "lease": null, "retry_in": 86_400_000 }),
            )),
        ]);
        let auth = session("access-1", "refresh-1");
        let granted = take_fold_lease(&transport, &auth, &root(), channel, segment).await;
        assert_eq!(
            granted,
            Ok(FoldAnswer::Granted {
                lease,
                horizon: ambre_bus::Seq::<ambre_bus::Relay>::new(41),
                amendments,
                amendments_seq: ambre_bus::Seq::<ambre_bus::Relay>::new(7),
                expires_in: TimeSpan::<Ms>::new(30_000)
            })
        );
        let deferred = take_fold_lease(&transport, &auth, &root(), channel, segment).await;
        assert_eq!(
            deferred,
            Ok(FoldAnswer::Deferred {
                retry_in: TimeSpan::<Ms>::new(86_400_000)
            })
        );
        let url = format!("{BASE}/api/channels/{channel}/segments/{segment}/fold-lease");
        assert_eq!(
            transport.calls(),
            vec![(http::Method::Post, url.clone()), (http::Method::Post, url)]
        );
    }

    /// The fold snapshot uploads at the horizon, then the commit names the
    /// lease, the snapshot and how far the amendments reach (the Murmure
    /// segments spec).
    #[tokio::test]
    async fn a_fold_commit_uploads_at_the_horizon_then_names_the_reach() {
        let (channel, segment) = (Id::<Channel>::mint(), Id::<Segment>::mint());
        let (lease, given) = (Id::<Lease>::mint(), Id::<Snapshot>::mint());
        let link = serde_json::json!({
            "upload_url": "https://store.test/o?sig=x",
            "s3_key": "snapshots/o",
            "snapshot_id": given.to_string(),
        });
        let transport = Scripted::new([
            Ok((200, serde_json::json!({ "snapshot_id": given.to_string() }))),
            Ok((200, link)),
            Ok((200, serde_json::Value::Null)),
            Ok((200, serde_json::json!({ "snapshot_id": given.to_string() }))),
            Ok((200, serde_json::json!({ "folded": null }))),
            Ok((204, serde_json::Value::Null)),
        ]);
        let auth = session("access-1", "refresh-1");
        let upload = upload(
            segment.document_id(),
            ambre_bus::Seq::<ambre_bus::Relay>::new(41),
        );
        let reach = FoldReach {
            lease,
            amendments_seq: ambre_bus::Seq::<ambre_bus::Relay>::new(7),
        };
        let committed =
            commit_fold(&transport, &auth, &root(), channel, segment, reach, upload).await;
        assert_eq!(committed, Ok(()));
        let sent = transport.sent.borrow();
        let json = |at: usize| -> serde_json::Value {
            serde_json::from_slice(sent[at].body.as_ref().expect("a body").1.as_bytes())
                .expect("json")
        };
        assert_eq!(json(3)["covered_seq"], 41, "the fold covers the horizon");
        let commit = sent.len() - 1;
        assert_eq!(
            sent[commit].url.reveal(),
            format!("{BASE}/api/channels/{channel}/segments/{segment}/fold")
        );
        assert_eq!(
            json(commit),
            serde_json::json!({
                "lease_id": lease.to_string(),
                "snapshot_id": given.to_string(),
                "amendments_seq": 7,
            })
        );
    }

    /// A confirmation that settled a fold names the amendments the relay
    /// erased (the Murmure segments spec).
    #[tokio::test]
    async fn a_confirmation_that_settles_a_fold_names_the_erased_amendments() {
        let (document, snapshot, amendments) = (
            Id::<Document>::mint(),
            Id::<Snapshot>::mint(),
            Id::<Document>::mint(),
        );
        let transport = Scripted::new([Ok((
            200,
            serde_json::json!({ "folded": amendments.to_string() }),
        ))]);
        let auth = session("access-1", "refresh-1");
        let folded = send_vouch(
            &transport,
            &auth,
            &root(),
            document,
            snapshot,
            &Vouch::Confirm(crate::pipeline::BlobConfirmation {
                signature: FixedBytes::from_array([0; 64]),
                blob: FixedBytes::from_array([0; 32]),
                head: None,
            }),
        )
        .await;
        assert_eq!(folded, Ok(Some(amendments)));
    }
}
