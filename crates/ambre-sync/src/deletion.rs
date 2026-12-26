//! The deletion of the account (`ambre-spec-session.md` section 3).
//!
//! The relay cannot sign a departure, so this worker leaves each document the
//! account shares with another owner, one at a time. The departure of a space
//! signs for its channels. The relay then erases
//! the account in one transaction. A run that stops begins again from the
//! plan of the relay, so it leaves only what is left.

use ambre_bus::{
    AuthFailure, DeletionAsk, DeletionPlan, DeletionStep, Departures, Holding, LogicEvent, Request,
    RestEvent, Seq,
};
use ambre_core::{Count, DeletionStanding, FixedBytes};
use ambre_protocol::Elsewhere;
use ambre_protocol::account_deletion::{AccountDeletion, deletion_transcript};

use crate::auth::{KeyWriteFailure, open_account};
use crate::channels::{LeaveRoute, depart};
use crate::event::SyncEvent;
use crate::http::{self, ApiRoot, AuthContext, HttpError, Method, Transport, Url};
use crate::sharing::{Author, OwnKeys, ShareHttp, Written, leave_document};
use crate::state::SyncState;

/// The session a deletion runs in.
struct Account<'a, T> {
    transport: &'a T,
    auth: &'a AuthContext,
    api: &'a Url<ApiRoot>,
    author: &'a Author,
    /// Opens the account's own copy of a key, which seals the first entry of
    /// the log the departure walks.
    own: &'a OwnKeys,
}

/// The requests of a departure, over the transport of the deletion.
struct Via<'a, T>(&'a T, &'a AuthContext);

impl<T: Transport> ShareHttp for Via<'_, T> {
    async fn get_json<R: serde::de::DeserializeOwned>(
        &self,
        url: &Url<http::Route>,
    ) -> Result<R, HttpError> {
        http::get_json_auth_via(self.0, url, self.1).await
    }
    async fn post_json<B: serde::Serialize, R: serde::de::DeserializeOwned>(
        &self,
        url: &Url<http::Route>,
        body: &B,
    ) -> Result<R, HttpError> {
        http::send_json_auth_read_via(self.0, Method::Post, url, body, self.1).await
    }
    async fn delete<B: serde::Serialize>(
        &self,
        url: &Url<http::Route>,
        body: &B,
    ) -> Result<(), HttpError> {
        http::send_json_auth_via(self.0, Method::Delete, url, body, self.1).await
    }
    async fn patch<B: serde::Serialize>(
        &self,
        url: &Url<http::Route>,
        body: &B,
    ) -> Result<(), HttpError> {
        http::send_json_auth_via(self.0, Method::Patch, url, body, self.1).await
    }
}

impl<T: Transport> Account<'_, T> {
    /// Leaves one document, by a removal the user signs at the end of its
    /// log. A direct message they never answered is declined.
    ///
    /// The departure names the snapshots of the user that stand
    /// (`SYNC-401`), and one of a space signs for its channels
    /// (`SYNC-403`). The trash refuses the read that lists them: a document
    /// there is left with no name.
    async fn depart(&self, holding: &Holding) -> Result<(), HttpError> {
        let me = self.author.user_id;
        let document = holding.id;
        if holding.standing != DeletionStanding::Decline {
            let left = leave_document(
                &Via(self.transport, self.auth),
                document,
                self.author,
                Written::default(),
                self.api,
                self.own,
                None,
            )
            .await;
            match left.map_err(HttpError::from) {
                Err(e) if e.is(ambre_core::RefusalCode::InTrash) => {}
                ended => return ended,
            }
        }
        let (read, write, method, elsewhere) = match (holding.standing, holding.channel) {
            (DeletionStanding::Decline, Some(channel)) => {
                let route = format!("/channels/{channel}/decline");
                (route.clone(), route, Method::Post, Elsewhere::Zero)
            }
            _ => (
                format!("/documents/{document}/departure"),
                format!("/documents/{document}/share/{me}"),
                Method::Delete,
                Elsewhere::Uncapped,
            ),
        };
        let (read, write) = (self.api.route(read), self.api.route(write));
        let route = LeaveRoute {
            read: &read,
            write: (method, &write),
            elsewhere,
        };
        depart(self.transport, self.auth, self.author, route).await
    }

    /// Answers `ask`: the plan, or `None` once the relay erased the account.
    /// A run answers the plan too, when something is left to settle.
    ///
    /// The plan is read before the first departure, and the passphrase is
    /// checked before it: a departure cannot be taken back (`SYNC-389`).
    async fn answer(
        &self,
        ask: DeletionAsk,
        tell: impl Fn(DeletionStep),
    ) -> Result<Option<DeletionPlan>, KeyWriteFailure> {
        let url = self.api.route("/account/deletion");
        let plan: DeletionPlan = http::get_wire_auth_via(self.transport, &url, self.auth)
            .await
            .and_then(|answer| answer.open())
            .map_err(KeyWriteFailure::Http)?;
        let passphrase = match ask {
            DeletionAsk::Run(passphrase) if plan.is_settled() => passphrase,
            DeletionAsk::Run(_) | DeletionAsk::Plan | DeletionAsk::Channel { .. } => {
                return Ok(Some(plan));
            }
        };
        let (seed, sealed_under) =
            open_account(self.transport, self.auth, self.api, &passphrase).await?;
        drop(passphrase);
        let total = Count::of(plan.departures().count());
        let mut left = Count::<Departures>::ZERO;
        let mut departures = plan.departures();
        loop {
            tell(DeletionStep::Leaving { left, total });
            let Some(holding) = departures.next() else {
                break;
            };
            self.depart(holding).await.map_err(KeyWriteFailure::Http)?;
            left = left.incremented();
        }
        let signed = deletion_transcript(&self.author.user_id, &sealed_under);
        let signature =
            ed25519_dalek::Signer::sign(&seed.derive_signing_key(), signed.as_bytes()).to_bytes();
        let body = AccountDeletion {
            sealed_under,
            signature: FixedBytes::from_array(signature),
        };
        http::send_json_auth_via(self.transport, Method::Post, &url, &body, self.auth)
            .await
            .map_err(KeyWriteFailure::Http)?;
        Ok(None)
    }
}

/// Tells the page how far the deletion it asked for under `id` went.
#[inline(never)]
fn tell(logic_tx: &crate::LogicSink, id: Seq<Request>, step: DeletionStep) {
    let _ = logic_tx.send(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::Deletion(step),
    });
}

impl SyncState {
    /// Reads what the deletion of the account takes, or runs it.
    pub(crate) fn handle_deletion(&self, id: Seq<Request>, ask: DeletionAsk) {
        if let DeletionAsk::Channel {
            channel_id,
            document_id,
        } = ask
        {
            let route = format!("/channels/{channel_id}").into();
            let deleted = RestEvent::DocumentDeleted { document_id };
            return self.send_bare(id, Method::Delete, route, deleted);
        }
        let (Some(tx), Some(author), Some(exchange_key)) = (
            self.event_tx.clone(),
            self.author(),
            self.exchange_key.clone(),
        ) else {
            let stopped = DeletionStep::Stopped(AuthFailure::SessionEnded);
            return self.reply(id, RestEvent::Deletion(stopped));
        };
        let auth = self.auth_context();
        let api = Url::<ApiRoot>::of(self.url_scheme, &self.api_base);
        let logic_tx = self.logic_tx.clone();
        let own = self.own_keys_with(exchange_key);
        crate::spawn(async move {
            let tell = |step| tell(&logic_tx, id, step);
            let account = Account {
                transport: &http::Fetch,
                auth: &auth,
                api: &api,
                author: &author,
                own: &own,
            };
            let step = match account.answer(ask, &tell).await {
                Ok(Some(plan)) => DeletionStep::Plan(plan),
                Ok(None) => {
                    let _ = tx.send(SyncEvent::AccountDeleted);
                    return;
                }
                Err(KeyWriteFailure::Auth(cause)) => DeletionStep::Stopped(cause),
                Err(KeyWriteFailure::Http(e)) => {
                    crate::log::warning!("Sync: the deletion of the account stopped: {e}");
                    DeletionStep::Stopped(AuthFailure::Api(e.failure()))
                }
            };
            tell(step);
        });
    }

    /// The account is deleted, from this device or another one (`SYNC-388`).
    /// The keys and the kept record go, then the page is told, which erases
    /// the local store.
    pub(crate) fn account_deleted(&mut self) {
        let vault = self.kept.vault.clone();
        self.forget_kept_profile();
        self.push_device = None;
        self.handle_logout();
        let logic_tx = self.logic_tx.clone();
        crate::spawn(async move {
            vault.erase_under_lock().await;
            let _ = logic_tx.send(LogicEvent::Rest {
                id: None,
                evt: RestEvent::AccountDeleted,
            });
        });
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "deletion_tests.rs"]
mod tests;
