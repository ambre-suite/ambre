//! A member whom a stranger adds to a direct message is asked first
//! (`SRV-437`). The relay serves no key of the channel before an accept, so
//! a request carries names alone, and an answer carries none.

use super::*;
use ambre_bus::{AnswerOutcome, DirectAnswer, DirectRequest, Request, RestEvent, Seq};

/// One row of `GET /api/channels/requests` (`SRV-440`). The `meta` it names
/// is left unread: this client opens nothing of the channel before an
/// accept.
#[derive(serde::Deserialize)]
pub(super) struct DirectRequestEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    channel_id: Id<Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    from: Id<User>,
    from_name: ambre_core::Validated<ambre_core::DisplayName>,
    #[serde(default)]
    peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// `GET /api/channels/requests`: the requests of the caller, oldest first.
#[derive(serde::Deserialize)]
pub(super) struct DirectRequestsResponse {
    requests: Vec<DirectRequestEntry>,
}

impl SyncState {
    /// List the direct messages that wait for this user's answer
    /// (`SRV-440`). A failure answers nothing: the next listing of the
    /// channels asks again. `id` is `None` for the listing a reopened socket
    /// asks on its own, since no push tells of a new request.
    pub(crate) fn handle_list_direct_requests(&mut self, id: Option<Seq<Request>>) {
        let asked = self.direct_requests_asked.issue();
        let Some(tx) = self.event_tx.clone() else {
            crate::log::warning!("Sync: no relay on this transport, no direct requests");
            return;
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let result = list_direct_requests(&http::Fetch, &auth, &base).await;
            let _ = tx.send(SyncEvent::DirectRequestsListed { id, asked, result });
        });
    }

    /// The answer of
    /// [`handle_list_direct_requests`](Self::handle_list_direct_requests),
    /// on the Sync loop. An answer a later listing overtook answers nothing.
    pub(crate) fn direct_requests_listed(
        &self,
        (id, asked): (
            Option<Seq<Request>>,
            ambre_core::Seq<crate::generation::Listing>,
        ),
        result: Result<Vec<DirectRequest>, http::HttpError>,
    ) {
        if asked != self.direct_requests_asked.latest() {
            return;
        }
        match result {
            Ok(requests) => self.send_to_logic(LogicEvent::Rest {
                id,
                evt: RestEvent::DirectRequests { requests },
            }),
            Err(error) => {
                crate::log::warning!("Sync: listing the direct requests failed: {error}");
            }
        }
    }

    /// Send `answer` to the request of `channel_id` (`SRV-438`,
    /// `SRV-439`). Every outcome answers, so the row the view held is
    /// settled. A decline carries the removal this user signs on the log of
    /// the channel's `meta`, so the log and the rows agree (`SRV-439`).
    pub(crate) fn handle_answer_direct_request(
        &self,
        id: Seq<Request>,
        channel_id: Id<Channel>,
        answer: DirectAnswer,
    ) {
        let failed = RestEvent::DirectRequestAnswered {
            channel_id,
            answer,
            outcome: AnswerOutcome::Failed,
        };
        let Some(tx) = self.event_tx.clone() else {
            crate::log::warning!("Sync: no relay on this transport, no answer sent");
            return self.reply(id, failed);
        };
        let answering = match answer {
            DirectAnswer::Accept => Answering::Accept,
            DirectAnswer::Decline => {
                let signer = self.author().zip(self.exchange_key.as_ref());
                let Some((author, exchange)) = signer else {
                    crate::log::warning!("Sync: a decline needs the keys of the session");
                    return self.reply(id, failed);
                };
                Answering::Decline(Box::new(Decliner {
                    author,
                    exchange: crate::sharing::own_exchange_key(exchange),
                }))
            }
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let outcome =
                answer_direct_request(&http::Fetch, &auth, &base, channel_id, &answering).await;
            let _ = tx.send(SyncEvent::DirectRequestAnswered {
                id,
                channel_id,
                answer,
                outcome,
            });
        });
    }
}

/// Read the requests of the signed-in user from the relay.
pub(super) async fn list_direct_requests(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
) -> Result<Vec<DirectRequest>, http::HttpError> {
    let url = base.route("/channels/requests");
    let answer: DirectRequestsResponse = http::get_json_auth_via(transport, &url, auth).await?;
    Ok(answer
        .requests
        .into_iter()
        .map(|entry| DirectRequest {
            channel_id: entry.channel_id,
            from: entry.from,
            from_name: entry.from_name,
            peers: entry.peers,
        })
        .collect())
}

/// Who signs the removal a decline carries: this user, under the exchange
/// key of the session.
pub(super) struct Decliner {
    pub(super) author: crate::sharing::Author,
    pub(super) exchange: FixedBytes<ambre_core::ExchangePublicKey>,
}

/// An answer as the task sends it: a decline carries its signer.
pub(super) enum Answering {
    Accept,
    Decline(Box<Decliner>),
}

/// Post an answer to the request of `channel_id`, and read the relay's
/// verdict. A decline reads the head of the log of `meta` first, at
/// `GET /api/channels/{id}/decline`, as a self-join reads its own.
pub(super) async fn answer_direct_request(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
    channel_id: Id<Channel>,
    answering: &Answering,
) -> AnswerOutcome {
    let result = match answering {
        Answering::Accept => {
            let url = base.route(format!("/channels/{channel_id}/accept"));
            let body = http::EmptyBody {};
            http::send_json_auth_via(transport, http::Method::Post, &url, &body, auth).await
        }
        Answering::Decline(decliner) => {
            let url = base.route(format!("/channels/{channel_id}/decline"));
            async {
                let head: http::JoinHeadResponse =
                    http::get_json_auth_via(transport, &url, auth).await?;
                let body = decline_removal(decliner, &head).map_err(http::HttpError::from)?;
                http::send_json_auth_via(transport, http::Method::Post, &url, &body, auth).await
            }
            .await
        }
    };
    outcome_of(&result)
}

/// The removal a decliner signs at the end of the log `head` names. It is a
/// revoke of themself, with no key and no write to cap (`SRV-439`). The relay served
/// them no key, so no document holds a write of theirs.
pub(super) fn decline_removal(
    decliner: &Decliner,
    head: &http::JoinHeadResponse,
) -> Result<http::LeaveRequest, SyncError> {
    let Decliner { author, exchange } = decliner;
    let previous = head
        .last
        .as_ref()
        .and_then(digest_of)
        .ok_or(SyncError::Malformed(Part::JoinHead))?;
    let draft = membership_log::Draft {
        document: head.meta_id.document_id(),
        member: author.user_id,
        member_key: author.public(),
        member_exchange_key: *exchange,
        member_keys: author.member_keys,
        wrap: None,
        act: ambre_protocol::MembershipAct::Revoke,
        role: head.role,
        key: None,
    };
    let entries = membership_log::sign_channel_capped(
        draft,
        (None, ambre_protocol::Elsewhere::Zero),
        Vec::new(),
        membership_log::LogHead {
            position: head.length,
            previous: Some(previous),
        },
        author.user_id,
        &author.signing_key,
    )?;
    let mut encoded = entries
        .iter()
        .map(membership_log::encode)
        .collect::<Result<Vec<_>, _>>()?
        .into_iter();
    Ok(http::LeaveRequest {
        entry: encoded.next(),
        continued: encoded.collect(),
    })
}

/// The verdict a relay's answer to an accept or a decline reads as. A 403
/// means the relay holds no request of this user there any more
/// (`SRV-438`, `SRV-439`).
pub(super) fn outcome_of(result: &Result<(), http::HttpError>) -> AnswerOutcome {
    match result {
        Ok(()) => AnswerOutcome::Done,
        Err(http::HttpError::Refused { status, .. }) if status.get() == 403 => AnswerOutcome::Gone,
        Err(error) => {
            crate::log::warning!("Sync: the answer to a direct request failed: {error}");
            AnswerOutcome::Failed
        }
    }
}

/// The unit tests of the requests of a direct message and their answers.
#[cfg(test)]
#[path = "requests_tests.rs"]
mod tests;
