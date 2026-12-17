//! A members answer that says a rotation is owed carries no new key, and
//! records the debt instead (`SYNC-128`).

use super::*;

impl SyncState {
    /// Fetches this client's newly wrapped key, unwraps it and installs it.
    /// A members answer that says a rotation is owed carries no new key: a
    /// member left, and the debt is recorded instead (`SYNC-128`).
    pub(crate) fn fetch_rotated_key(&self, document_id: Id<Document>) {
        let (Some(tx), Some(ek)) = (self.event_tx.clone(), self.exchange_key.clone()) else {
            return;
        };
        let own_keys = self.own_keys_with(ek);
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        let rule = self.log_rule(document_id);
        let log_document = self.log_document(document_id);
        let doc_type = self.documents.get(&document_id).map(|doc| doc.doc_type);
        // A departure this client already walked stands, even when the log
        // served now omits it (`SYNC-223`).
        let departed = self
            .documents
            .get(&document_id)
            .and_then(|doc| doc.departed);
        let roots = doc_type.map(|doc_type| self.roots(document_id, doc_type));
        // The footing the session holds for the log. The served log walks
        // from it, never from the anchor of the served wrap (audit `W200`).
        let held = self.footing(document_id);
        crate::spawn(async move {
            let members_url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/documents/{document_id}/members"));
            let resp = match http::get_json_auth::<http::MembersResponse>(
                &members_url,
                auth.clone(),
            )
            .await
            {
                Ok(resp) => resp,
                Err(e) => {
                    crate::log::error!("Sync: KeyRotationRequired fetch members failed: {e}");
                    return;
                }
            };
            if resp.rotation_owed == ambre_core::RotationDebt::Owed {
                let _ = tx.send(SyncEvent::DebtFound { document_id });
                return;
            }

            // The new key was wrapped by the rotator, and the unwrap runs
            // against their exchange key, not our own.
            let (new_doc_key, anchor) =
                match Self::unwrap_anchored(&own_keys, log_document, &resp.members) {
                    Ok(unwrapped) => unwrapped,
                    Err(e) => {
                        crate::log::error!("Sync: KeyRotationRequired unwrap failed: {e}");
                        return;
                    }
                };

            // The link the rotator left reaches back from the new key
            // (`SYNC-117`). It counts only when a writer the log names
            // signed it (`SYNC-121`).
            let links =
                match http::try_fetch_key_links(url_scheme, &api_base, document_id, auth).await {
                    Ok(links) => links,
                    Err(e) => {
                        crate::log::error!("Sync: KeyRotationRequired fetch links failed: {e}");
                        return;
                    }
                };
            // A log cut before a revoke this client walked, or rooted
            // elsewhere, installs no key (audit `W200`).
            let (log, footing) = match crate::sharing::walk_from_footing(
                held,
                log_document,
                anchor,
                &resp.log,
                &rule,
            ) {
                Ok(walked) => walked,
                Err(e) => {
                    crate::log::error!("Sync: KeyRotationRequired log refused: {e}");
                    let _ = tx.send(SyncEvent::DebtUnsettled {
                        document_id,
                        message: format!("the served log was refused: {e}"),
                    });
                    return;
                }
            };
            let links = crate::chain::signed_by_writers(links, &log.link_signers());
            // The new key passes the checks of an open before it becomes
            // current (`SYNC-200`, `SYNC-202`, `SYNC-348`).
            let own = crate::sharing::own_exchange_key(own_keys.exchange());
            // A document not open at the ask checks nothing. Its key may
            // rekey a light subscription alone, never an open, which the
            // event says (`SYNC-355`, audit `W600`).
            let Some(roots) = roots else {
                let _ = tx.send(SyncEvent::UncheckedKeyRotated {
                    document_id,
                    new_doc_key,
                });
                return;
            };
            let vouch = crate::key_vouch::KeyVouch::of(
                &log,
                &rule,
                &own,
                &resp.members,
                &roots,
                resp.rotation_owed,
            )
            .knowing(departed);
            let new_doc_key = match vouch.vouch(log_document, new_doc_key, &links) {
                Ok(key) => key,
                Err(refusal) => {
                    crate::log::error!("Sync: KeyRotationRequired key refused: {refusal:?}");
                    // A payment the relay answered settled stays owed: the
                    // next edit tries again, and none seals meanwhile
                    // (`SYNC-223`).
                    let _ = tx.send(SyncEvent::DebtUnsettled {
                        document_id,
                        message: format!("the rotated key was refused: {refusal:?}"),
                    });
                    return;
                }
            };
            let _ = tx.send(SyncEvent::KeyRotated {
                document_id,
                new_doc_key,
                links,
                departed: vouch.departed(),
            });
            if let Some(footing) = footing {
                let _ = tx.send(SyncEvent::FootingAdvanced {
                    document_id,
                    footing,
                });
            }
        });
    }

    /// The relay refused our frame at `clock` because the document owes a
    /// rotation (`SRV-123`). The clock is still free. Under the current key the
    /// debt is paid first; under an older one the frame is sent again now
    /// (`SYNC-128`, `SYNC-129`).
    pub(crate) fn handle_key_refused(
        &mut self,
        document_id: Id<Document>,
        key_id: FixedBytes<KeyId>,
        clock: Seq<DeltaAuthor>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let current = doc_state.doc_key.id();
        match doc_state.rekey.refused(key_id, clock, current) {
            Refusal::Stale | Refusal::Wait => {}
            Refusal::Settle => self.start_settle(document_id),
            Refusal::Resend => {
                let refused = doc_state.rekey.take_refused(current);
                self.resend_refused(document_id, refused, Vec::new());
            }
        }
    }
}
