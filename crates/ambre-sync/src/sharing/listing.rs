//! Each reading walks the log the relay serves from this client's anchor,
//! and answers the Logic thread or the call with what it found.

use super::*;

/// Inputs for [`list_members_task`].
pub(crate) struct ListMembersParams {
    /// The request to answer, `None` for a refresh of the directory alone.
    pub id: Option<Seq<Request>>,
    /// Which listing of this document this is, so an answer older than the
    /// directory held changes nothing (`SYNC-037`).
    pub asked: ambre_core::Seq<crate::generation::Listing>,
    pub document_id: Id<Document>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// Unwraps our own row, whose seal carries the log anchor (`SYNC-104`).
    pub exchange_key: StaticSecret,
    /// The rule the document's log walks under (`SYNC-106`).
    pub rule: LogRule,
    /// The document whose log the answer serves: the `meta` of the channel
    /// that groups the document, or the document itself (`SYNC-229`).
    pub log_document: Id<Document>,
    /// Where the log the open accepted stands. A listing that passes
    /// through its head moves it on (audit `P27`).
    pub footing: Option<Footing>,
}

/// Member-list orchestration: GET the members, map them, emit
/// `SyncEvent::DocumentMembersReady`; on failure emit `SyncEvent::HttpError`.
/// A log that does not extend the footing the session holds is a failure
/// too: it emits `SyncEvent::DocumentMembersFailed` and changes nothing
/// (audit `W201`).
pub(crate) async fn list_members_task<H: ShareHttp>(
    http: &H,
    p: ListMembersParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
) {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/members", p.document_id));
    match http.get_json::<http::DocumentMembersResponse>(&url).await {
        Ok(resp) => {
            // Refresh the presence directory off the same response
            // (`ambre-spec-membership.md`). Membership just changed often enough to ask
            // for the list. This is where a new member becomes resolvable and a revoked
            // one stops resolving, with no extra round-trip.
            // Each row carries what the log says of it (`SYNC-108`). A
            // document the session holds a footing for walks from it, never
            // from the anchor this answer serves. A log the relay rooted or
            // cut changes nothing: directory, writers, word, heads, departure
            // and revoke stay as they are (audit `W201`).
            let walked = match p.footing {
                Some(footing) => match footing.walk(&resp.log, &p.rule) {
                    Ok(walked) => Some(walked),
                    Err(e) => {
                        crate::log::warning!(
                            "[Sync] doc={}: a member listing walked a log that does not extend the one this session holds",
                            p.document_id
                        );
                        if let Some(id) = p.id {
                            let _ = event_tx.send(SyncEvent::http_error(id, e));
                        }
                        // A head under check hears of it, as of a failed read
                        // (`SYNC-220`): its edits keep waiting.
                        let _ = event_tx.send(SyncEvent::DocumentMembersFailed {
                            document_id: p.document_id,
                            asked: p.asked,
                        });
                        return;
                    }
                },
                None => None,
            };
            let footing = walked.as_ref().map(AnchoredLog::footing);
            let log = match walked {
                Some(walked) => walked.into_log(),
                None => served_log_under(p.log_document, &p.exchange_key, &resp, &p.rule).0,
            };
            let signing_keys = presence_directory_under(
                &log,
                resp.members
                    .iter()
                    .map(|m| (m.user_id, m.signing_pub_key.key())),
            );
            let word = membership_log::SpaceWord::of(&log);
            let heads = log.heads();
            // The caps of a revoke bind the document they name (`SYNC-311`).
            let writers = membership_log::Writers::under_in(&log, &p.rule, p.document_id);
            let departed = log.departed_at();
            let revoked = log.revoked_at();
            let root = p.rule.root_of(&log);
            let rotation_owed = resp.rotation_owed;
            let members = map_members(resp.members, &log);
            let _ = event_tx.send(SyncEvent::DocumentMembersReady {
                id: p.id,
                asked: p.asked,
                document_id: p.document_id,
                word,
                rotation_owed,
                members,
                signing_keys,
                heads,
                writers,
                departed,
                revoked,
                root,
            });
            if let Some(footing) = footing {
                advanced(event_tx, p.document_id, footing);
            }
        }
        Err(e) => match p.id {
            Some(id) => {
                let _ = event_tx.send(SyncEvent::http_error(id, e));
            }
            // No one waits on a refresh of the directory alone: the
            // directory it held stays, and the next change asks again. A
            // log head under check hears of it (`SYNC-220`).
            None => {
                crate::log::warning!("Sync: the members could not be read again: {e}");
                let _ = event_tx.send(SyncEvent::DocumentMembersFailed {
                    document_id: p.document_id,
                    asked: p.asked,
                });
            }
        },
    }
}

/// What [`call_log_task`] reads: the `meta` document of the channel of a call.
pub(crate) struct CallLogParams {
    pub document_id: Id<Document>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// Unwraps our own row, whose seal carries the log anchor (`SYNC-104`).
    pub exchange_key: StaticSecret,
    /// The rule the log walks under (`SYNC-106`).
    pub rule: LogRule,
    /// What this client holds out of band to root the log on, as an open of the
    /// `meta` would (`CALL-134`).
    pub roots: crate::key_vouch::Roots,
}

/// The log of the channel of a call that `resp` serves. It counts once it stands on what an
/// open of the `meta` checks before any key (`CALL-134`, audit `N27`). The relay can wrap a
/// key of its own to this client, and root a log of its own on it. The anchor alone then
/// proves nothing. `None` for a log the relay alone vouches for.
pub(crate) fn rooted_call_log(
    p: &CallLogParams,
    resp: &http::DocumentMembersResponse,
) -> Option<Log> {
    let (log, _) = served_log_under(p.document_id, &p.exchange_key, resp, &p.rule);
    let rows = resp
        .members
        .iter()
        .map(|m| (m.exchange_pub_key.key(), m.wrapper_exchange_pub_key.key()));
    let vouch = crate::key_vouch::KeyVouch::of_rows(
        &log,
        &p.rule,
        &own_exchange_key(&p.exchange_key),
        rows,
        &p.roots,
        resp.rotation_owed,
    );
    match vouch.rooted() {
        Ok(()) => Some(log),
        Err(refusal) => {
            crate::log::warning!(
                "Sync: the log of the channel of a call stands on no root: {refusal:?}"
            );
            None
        }
    }
}

/// Reads the membership log of the channel of a call, walked from our anchor, and answers
/// [`SyncEvent::CallLog`]. A failed read answers nothing: the call keeps the log it held,
/// and the next change of the members reads it again. A log that stands on no root
/// answers `None` (`CALL-134`).
#[cfg_attr(
    all(not(test), not(target_arch = "wasm32")),
    expect(dead_code, reason = "only the wasm transport of a call reads its log")
)]
pub(crate) async fn call_log_task<H: ShareHttp>(
    http: &H,
    p: CallLogParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
) {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/members", p.document_id));
    match http.get_json::<http::DocumentMembersResponse>(&url).await {
        Ok(resp) => {
            let _ = event_tx.send(SyncEvent::CallLog {
                meta: p.document_id,
                log: rooted_call_log(&p, &resp),
            });
        }
        Err(e) => crate::log::warning!("Sync: the log of the call was not read: {e}"),
    }
}

/// What an ask of who is in a call read. The seats are `None` on a failed read. The log of the
/// channel is there when the ask was given one to read.
#[cfg_attr(
    not(target_arch = "wasm32"),
    expect(dead_code, reason = "only the wasm transport asks the relay")
)]
pub(crate) struct RosterRead {
    pub roster: Option<ambre_protocol::signaling::CallRoster>,
    pub log: Option<Log>,
}

/// Asks the relay who is in `call` of `channel` (`CALL-070`). It reads the membership log of
/// the channel too when `log` names it (the Murmure calls spec).
#[cfg_attr(
    all(not(test), not(target_arch = "wasm32")),
    expect(dead_code, reason = "only the wasm transport asks the relay")
)]
pub(crate) async fn call_roster_task<H: ShareHttp>(
    http: &H,
    call: Id<ambre_core::id::Call>,
    channel: Id<Channel>,
    scheme: crate::http::UrlScheme,
    base: &crate::http::Url<crate::http::RelayHost>,
    log: Option<CallLogParams>,
) -> RosterRead {
    let url = crate::http::Url::<crate::http::ApiRoot>::of(scheme, base)
        .route(format!("/call-rosters/{call}?channel={channel}"));
    let roster = match http
        .get_json::<ambre_protocol::signaling::CallRoster>(&url)
        .await
    {
        Ok(roster) => Some(roster),
        Err(e) => {
            crate::log::warning!("Sync: who is in the call was not read: {e}");
            None
        }
    };
    let log = match log {
        Some(p) => {
            let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
                .route(format!("/documents/{}/members", p.document_id));
            match http.get_json::<http::DocumentMembersResponse>(&url).await {
                Ok(resp) => rooted_call_log(&p, &resp),
                Err(e) => {
                    crate::log::warning!(
                        "Sync: the log of the channel of a call was not read: {e}"
                    );
                    None
                }
            }
        }
        None => None,
    };
    RosterRead { roster, log }
}
