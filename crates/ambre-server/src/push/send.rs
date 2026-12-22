//! The queue of pushes and the worker that sends them (`PUSH-014` to
//! `PUSH-017`, `PUSH-016`).
//!
//! The write path of a message hands the worker one job and never waits: a
//! full queue drops the job (`PUSH-016`). The worker reads the devices of
//! the channel. It keeps those whose level the message wakes and that hold
//! no open socket, and posts each an empty push.

use std::sync::Arc;

use ambre_core::id::{Channel, Id, PushSubscription, User};
use ambre_core::{HttpStatus, NotifyLevel, PushRoute, Sec, TimeSpan};
use tokio::sync::mpsc;

use super::endpoint::{PushEndpoint, PushServices};
use super::vapid::{TOKEN_LIFETIME, VapidKey, VapidSubject};
use crate::state::AppState;

/// The jobs the queue holds before it drops one (`ambre-spec-budgets.md`
/// section 6, `PUSH-016`).
pub const QUEUE_CAPACITY: usize = 1024;

/// How long the push service keeps a push for an offline device: a day, past
/// which a wake for an old message is noise.
const PUSH_TTL: TimeSpan<Sec> = TimeSpan::<Sec>::new(86_400);

/// How long one post may take before the worker gives up on it.
const POST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// One message of a channel that may wake devices.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanOut {
    pub channel: Id<Channel>,
    /// The author, whose own devices are never woken.
    pub sender: Id<User>,
    /// Who the message names, as its sender told the relay (`PUSH-012`).
    pub route: Option<PushRoute>,
}

/// Whether this relay sends pushes, and with what (`PUSH-006`).
#[derive(Clone, Default)]
pub enum PushState {
    /// No VAPID key: the relay answers that push is off.
    #[default]
    Off,
    /// The key, the services and the queue of the worker.
    On(Arc<Pusher>),
}

impl PushState {
    /// The public key a client subscribes under, `None` when push is off.
    pub fn public_key(&self) -> Option<&str> {
        match self {
            Self::Off => None,
            Self::On(pusher) => Some(pusher.key.public_key()),
        }
    }

    /// The endpoint `text` names, when push is on and the services list it
    /// (`PUSH-005`). `None` when push is off.
    pub fn admit(
        &self,
        text: &str,
    ) -> Option<Result<PushEndpoint, super::endpoint::EndpointRefusal>> {
        match self {
            Self::Off => None,
            Self::On(pusher) => Some(pusher.services.admit(text)),
        }
    }

    /// Hands the worker a message, without waiting (`PUSH-016`). A full
    /// queue or push off drops it.
    pub fn enqueue(&self, job: FanOut) {
        if let Self::On(pusher) = self
            && pusher.jobs.try_send(job).is_err()
        {
            tracing::warn!("push queue full or closed: a message wakes no device");
        }
    }
}

/// What a push needs: the key, the contact, the services and the queue.
pub struct Pusher {
    key: VapidKey,
    subject: VapidSubject,
    services: PushServices,
    client: reqwest::Client,
    jobs: mpsc::Sender<FanOut>,
}

impl Pusher {
    /// A pusher, and the receiving end of its queue for [`run`].
    ///
    /// # Errors
    ///
    /// The HTTP client could not be built.
    pub fn start(
        key: VapidKey,
        subject: VapidSubject,
        services: PushServices,
    ) -> Result<(Self, mpsc::Receiver<FanOut>), reqwest::Error> {
        let (jobs, queue) = mpsc::channel(QUEUE_CAPACITY);
        // No redirect: a service that answers one would aim the relay at a
        // host off the list (`PUSH-005`).
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(POST_TIMEOUT)
            .build()?;
        Ok((
            Self {
                key,
                subject,
                services,
                client,
                jobs,
            },
            queue,
        ))
    }

    /// The push to `endpoint`, signed for its service. It carries no body:
    /// the service worker raises a notification that names nothing, and the
    /// relay seals no key toward the browser (`PUSH-027`).
    pub(crate) fn request(
        &self,
        endpoint: &PushEndpoint,
        topic: &str,
        urgency: Urgency,
    ) -> reqwest::RequestBuilder {
        let expires = crate::s3::unix_now().plus(TOKEN_LIFETIME);
        let authorization = self
            .key
            .authorization(&endpoint.audience(), &self.subject, expires);
        self.client
            .post(endpoint.as_str())
            .header("Authorization", authorization)
            .header("TTL", PUSH_TTL.get().to_string())
            .header("Urgency", urgency.as_str())
            .header("Topic", topic)
            .header("Content-Length", "0")
    }

    /// Posts one empty push to `endpoint`.
    async fn post(&self, endpoint: &PushEndpoint, topic: &str, urgency: Urgency) -> Delivery {
        let sent = self.request(endpoint, topic, urgency).send().await;
        match sent {
            Ok(answer) => Delivery::of(HttpStatus::new(answer.status().as_u16())),
            Err(e) => {
                tracing::debug!("push post failed: {}", e.without_url());
                Delivery::Failed
            }
        }
    }
}

/// How soon the service should deliver: a mention at once, any other
/// message when the device is awake anyway (RFC 8030 section 5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Urgency {
    High,
    Normal,
}

impl Urgency {
    /// The urgency of a message routed as `route` to `member`.
    pub fn of(member: &Id<User>, route: Option<&PushRoute>) -> Self {
        if route.is_some_and(|route| route.names(member)) {
            Self::High
        } else {
            Self::Normal
        }
    }

    /// The header value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Normal => "normal",
        }
    }
}

/// What the push service answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// The service took the push.
    Sent,
    /// The subscription is gone: expired, or the user revoked it
    /// (RFC 8030 section 7.3). The relay drops it (`PUSH-017`).
    Gone,
    /// Any other answer. The subscription stays: the next message tries again.
    Failed,
}

impl Delivery {
    /// The delivery an HTTP status names.
    pub const fn of(status: HttpStatus) -> Self {
        match status.get() {
            200..=299 => Self::Sent,
            404 | 410 => Self::Gone,
            _ => Self::Failed,
        }
    }
}

/// The topic of a channel's pushes. The service keeps the latest push per
/// topic for an offline device, so a backlog of messages wakes it once. The
/// 32 hex digits of the channel fit the 32 characters a topic takes.
pub fn topic_of(channel: &Id<Channel>) -> String {
    hex::encode(channel.as_bytes())
}

/// Serves the queue until every sender is gone. Each job is one message.
pub async fn run(state: Arc<AppState>, mut queue: mpsc::Receiver<FanOut>) {
    while let Some(job) = queue.recv().await {
        if let PushState::On(pusher) = &state.push
            && let Err(e) = fan_out(&state, pusher, &job).await
        {
            tracing::warn!("push fan-out failed: {e}");
        }
    }
}

/// Wakes the devices one message reaches (`PUSH-014`, `PUSH-015`).
async fn fan_out(
    state: &AppState,
    pusher: &Pusher,
    job: &FanOut,
) -> Result<(), crate::error::AppError> {
    let topic = topic_of(&job.channel);
    for (target, urgency) in devices_to_wake(state, job).await? {
        // The list may have changed since the subscription was stored.
        let Ok(endpoint) = pusher.services.admit(&target.endpoint) else {
            drop_gone(state, &target.subscription).await;
            continue;
        };
        if pusher.post(&endpoint, &topic, urgency).await == Delivery::Gone {
            drop_gone(state, &target.subscription).await;
        }
    }
    Ok(())
}

/// The devices a message wakes, each with its urgency: a member's level
/// wakes on the message (`PUSH-014`), and no socket holds the device open
/// (`PUSH-015`).
pub(crate) async fn devices_to_wake(
    state: &AppState,
    job: &FanOut,
) -> Result<Vec<(crate::db::PushTarget, Urgency)>, crate::error::AppError> {
    let (members, targets) = crate::db::push_targets(&state.db, &job.channel, &job.sender).await?;
    let default = NotifyLevel::default_for(members);
    let mut woken = Vec::new();
    for target in targets {
        if !target
            .level
            .unwrap_or(default)
            .wakes(&target.member, job.route.as_ref())
        {
            continue;
        }
        if crate::redis_ops::device_is_online(&state.redis, &target.subscription).await? {
            continue;
        }
        let urgency = Urgency::of(&target.member, job.route.as_ref());
        woken.push((target, urgency));
    }
    Ok(woken)
}

/// Drops a subscription the relay may post to no more (`PUSH-017`).
async fn drop_gone(state: &AppState, subscription: &Id<PushSubscription>) {
    if let Err(e) = crate::db::drop_subscription(&state.db, subscription).await {
        tracing::warn!("dropping a refused push subscription failed: {e}");
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "send_tests.rs"]
mod tests;
