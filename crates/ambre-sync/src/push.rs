//! The push subscription of this device (`ambre-spec-push.md`).
//!
//! The page subscribes the browser under the relay's VAPID key and hands
//! the Sync worker the endpoint. The worker stores it on the relay and keeps
//! the id the relay answers. Each socket it opens names that id, so the
//! relay skips this device while a tab is open (`PUSH-022`). A sign-out
//! removes it (`PUSH-007`). The id lives in memory alone: the page
//! subscribes at each start, and the relay answers the same id for the
//! same endpoint.

use ambre_bus::{PushOutcome, Request, RestEvent, Seq};
use ambre_core::id::{Channel, Id, PushSubscription};
use ambre_core::{NotifyLevel, Opaque, PushEndpoints, PushKeys};
use ambre_protocol::ws::WsClientMsg;

use crate::event::SyncEvent;
use crate::http;
use crate::state::SyncState;

/// `GET /api/push/key`.
#[derive(serde::Deserialize)]
struct PushKeyResponse {
    public_key: Opaque<PushKeys>,
}

/// `POST /api/push/subscriptions`.
#[derive(serde::Serialize)]
struct SubscribeRequest<'a> {
    endpoint: &'a Opaque<PushEndpoints>,
}

/// The id the relay stored the device under.
#[derive(serde::Deserialize)]
struct SubscribeResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    id: Id<PushSubscription>,
}

/// `PUT /api/channels/{id}/push-level`.
#[derive(serde::Serialize)]
struct LevelRequest {
    level: NotifyLevel,
}

/// What a push request of the page came back with, on the Sync loop.
#[derive(Debug)]
pub(crate) enum PushAnswer {
    /// The key of the relay, `None` when push is off.
    Key(Option<Opaque<PushKeys>>),
    /// The device the relay stored, `None` when it refused it.
    Subscribed(Option<Id<PushSubscription>>),
    /// Whether the relay stored the level of `channel_id`.
    Level {
        channel_id: Id<Channel>,
        outcome: PushOutcome,
    },
}

impl SyncState {
    /// Asks the relay for its VAPID key. A relay with push off answers
    /// not-found, and the page subscribes nothing (`PUSH-006`).
    pub(crate) fn handle_push_key(&self, id: Seq<Request>) {
        let Some(tx) = self.event_tx.clone() else {
            return self.reply(id, RestEvent::PushKey { key: None });
        };
        let url = self.api_root().route("/push/key");
        let auth = self.auth_context();
        crate::spawn(async move {
            let key = match http::get_json_opt_auth::<PushKeyResponse>(&url, auth).await {
                Ok(answer) => answer.map(|a| a.public_key),
                Err(error) => {
                    crate::log::warning!("Sync: reading the push key failed: {error}");
                    None
                }
            };
            let _ = tx.send(SyncEvent::PushAnswered {
                id,
                answer: PushAnswer::Key(key),
            });
        });
    }

    /// Stores the endpoint of this device on the relay (`PUSH-003`).
    pub(crate) fn handle_subscribe_push(&self, id: Seq<Request>, endpoint: Opaque<PushEndpoints>) {
        let Some(tx) = self.event_tx.clone() else {
            return self.reply(
                id,
                RestEvent::PushSubscribed {
                    outcome: PushOutcome::Refused,
                },
            );
        };
        let url = self.api_root().route("/push/subscriptions");
        let auth = self.auth_context();
        crate::spawn(async move {
            let body = SubscribeRequest {
                endpoint: &endpoint,
            };
            let stored = http::post_json_auth::<_, SubscribeResponse>(&url, &body, auth).await;
            let device = match stored {
                Ok(answer) => Some(answer.id),
                Err(error) => {
                    crate::log::warning!("Sync: the relay did not store the device: {error}");
                    None
                }
            };
            let _ = tx.send(SyncEvent::PushAnswered {
                id,
                answer: PushAnswer::Subscribed(device),
            });
        });
    }

    /// Copies the level of `channel_id` to the relay (`PUSH-010`).
    pub(crate) fn handle_set_push_level(
        &self,
        id: Seq<Request>,
        channel_id: Id<Channel>,
        level: NotifyLevel,
    ) {
        let refused = RestEvent::PushLevelSet {
            channel_id,
            outcome: PushOutcome::Refused,
        };
        let Some(tx) = self.event_tx.clone() else {
            return self.reply(id, refused);
        };
        let url = self
            .api_root()
            .route(format!("/channels/{channel_id}/push-level"));
        let auth = self.auth_context();
        crate::spawn(async move {
            let body = LevelRequest { level };
            let sent =
                http::send_json_auth_via(&http::Fetch, http::Method::Put, &url, &body, &auth).await;
            let outcome = match sent {
                Ok(()) => PushOutcome::Stored,
                Err(error) => {
                    crate::log::warning!("Sync: the relay did not store the level: {error}");
                    PushOutcome::Refused
                }
            };
            let _ = tx.send(SyncEvent::PushAnswered {
                id,
                answer: PushAnswer::Level {
                    channel_id,
                    outcome,
                },
            });
        });
    }

    /// The answer of a push request, on the Sync loop. A stored device is
    /// kept and named on the open socket at once (`PUSH-008`).
    pub(crate) fn push_answered(&mut self, id: Seq<Request>, answer: PushAnswer) {
        let evt = match answer {
            PushAnswer::Key(key) => RestEvent::PushKey { key },
            PushAnswer::Subscribed(device) => {
                let outcome = match device {
                    Some(subscription) => {
                        self.push_device = Some(subscription);
                        self.name_push_device();
                        PushOutcome::Stored
                    }
                    None => PushOutcome::Refused,
                };
                RestEvent::PushSubscribed { outcome }
            }
            PushAnswer::Level {
                channel_id,
                outcome,
            } => RestEvent::PushLevelSet {
                channel_id,
                outcome,
            },
        };
        self.reply(id, evt);
    }

    /// Names this device on the open socket, after its authentication
    /// (`PUSH-008`). A socket with no device names none.
    pub(crate) fn name_push_device(&self) {
        if let Some(subscription) = self.push_device
            && (self.ws.is_some() || self.mock_ws_tx.is_some())
        {
            self.ws_send(&WsClientMsg::PushDevice { subscription });
        }
    }

    fn api_root(&self) -> http::Url<http::ApiRoot> {
        http::Url::<http::ApiRoot>::of(self.url_scheme, &self.api_base)
    }
}

/// Removes the subscription of this device from the relay, under the tokens
/// a sign-out still holds, before it revokes them (`PUSH-023`). It names
/// this device alone, so every other device of the account keeps its own
/// (`PUSH-024`).
pub(crate) async fn unsubscribe_device(
    transport: &impl http::Transport,
    base: &http::Url<http::ApiRoot>,
    device: Id<PushSubscription>,
    auth: &http::AuthContext,
) {
    let url = base.route(format!("/push/subscriptions/{device}"));
    if let Err(error) = http::delete_auth_via(transport, &url, auth).await {
        crate::log::warning!("Sync: removing the push subscription failed: {error}");
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
