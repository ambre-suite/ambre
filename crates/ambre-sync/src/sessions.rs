//! The open sessions of the account (`ambre-spec-session.md` section 3).
//!
//! The device names itself: its browser and its system, two bytes sealed
//! under the store key of the account. The relay stores the seal and reads
//! nothing of it (`ZK-072`). The seal binds the session it names, so the relay
//! cannot show the name of one device on another (`SYNC-383`).

use ambre_bus::{
    Browser, DeviceName, LogicEvent, OpenSession, Request, RestEvent, Seq, SessionAsk,
    SessionPlace, System,
};
use ambre_core::id::{Id, Session};
use ambre_core::{Aad, Confidential, Encoded, Instant, Plaintext, Relayed, SealedDevice};
use ambre_crypto::aead::{open_row, seal_row};
use ambre_crypto::keys::StoreKey;

use crate::event::SyncEvent;
use crate::http::{self, AuthContext, HttpError};
use crate::state::SyncState;

/// One session of `GET /api/sessions`, which answers this one first.
#[derive(serde::Deserialize)]
struct SessionJson {
    #[serde(with = "ambre_core::serde_id::text")]
    id: Id<Session>,
    name: Option<Encoded<SealedDevice>>,
    signed_in_at: Option<Instant<Relayed>>,
    last_used_at: Instant<Relayed>,
}

/// `PUT /api/sessions/current/name`.
#[derive(serde::Serialize)]
struct NameRequest {
    name: Encoded<SealedDevice>,
}

/// What a name is sealed for: the session it names, and nothing else.
fn context(session: &Id<Session>) -> Aad {
    Aad::new([b"session-v1:".as_slice(), session.as_bytes()].concat())
}

/// The name of `session`, sealed for the relay.
fn seal(name: DeviceName, session: &Id<Session>, key: &StoreKey) -> Option<Encoded<SealedDevice>> {
    let bytes = vec![name.browser as u8, name.system as u8];
    let sealed = seal_row(
        &Confidential::<Plaintext>::new(bytes),
        &context(session),
        key,
    );
    Some(Encoded::from_row(sealed.ok()?))
}

/// The name the relay holds for `session`. A name another key or another
/// session sealed opens as none, and so does a member of a later client.
fn open(
    sealed: Encoded<SealedDevice>,
    session: &Id<Session>,
    key: &StoreKey,
) -> Option<DeviceName> {
    let name = open_row(&sealed.into_row(), &context(session), key).ok()?;
    name.with_plaintext(|bytes| {
        let [browser, system] = bytes else {
            return None;
        };
        Some(DeviceName {
            browser: *Browser::ALL.get(usize::from(*browser))?,
            system: *System::ALL.get(usize::from(*system))?,
        })
    })
}

/// The device `agent` describes. Each browser also writes the names of the
/// ones it descends from, so the first that matches wins.
fn device_of(agent: &str) -> DeviceName {
    const BROWSERS: [(&str, Browser); 8] = [
        ("Edg", Browser::Edge),
        ("OPR/", Browser::Opera),
        ("SamsungBrowser", Browser::Samsung),
        ("Firefox/", Browser::Firefox),
        ("FxiOS", Browser::Firefox),
        ("CriOS", Browser::Chrome),
        ("Chrome/", Browser::Chrome),
        ("Safari/", Browser::Safari),
    ];
    const SYSTEMS: [(&str, System); 7] = [
        ("Android", System::Android),
        ("iPhone", System::Ios),
        ("iPad", System::Ios),
        ("CrOS", System::ChromeOs),
        ("Windows", System::Windows),
        ("Mac OS", System::MacOs),
        ("Linux", System::Linux),
    ];
    fn first<T: Copy>(agent: &str, marks: &[(&str, T)], other: T) -> T {
        // The search of `str` weighs 800 bytes in this module, for a text
        // read once.
        let holds = |mark: &[u8]| {
            agent
                .as_bytes()
                .windows(mark.len())
                .any(|part| part == mark)
        };
        marks
            .iter()
            .find(|(mark, _)| holds(mark.as_bytes()))
            .map_or(other, |(_, name)| *name)
    }
    DeviceName {
        browser: first(agent, &BROWSERS, Browser::Other),
        system: first(agent, &SYSTEMS, System::Other),
    }
}

/// The device this worker runs on.
fn this_device() -> DeviceName {
    #[cfg(target_arch = "wasm32")]
    let agent = {
        let read = |target: &wasm_bindgen::JsValue, name: &str| {
            js_sys::Reflect::get(target, &wasm_bindgen::JsValue::from_str(name)).ok()
        };
        read(&js_sys::global(), "navigator")
            .and_then(|navigator| read(&navigator, "userAgent")?.as_string())
            .unwrap_or_default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let agent = String::new();
    device_of(&agent)
}

/// Reads the open sessions. The device names itself when the relay holds no
/// name of it, or another one (`SYNC-382`). The name is no part of the answer:
/// a relay that refuses it still answers the list.
async fn list_via(
    transport: &impl http::Transport,
    auth: &AuthContext,
    key: &StoreKey,
    this: DeviceName,
) -> Result<Vec<OpenSession>, HttpError> {
    let api = auth.api_root();
    let held: Vec<SessionJson> =
        http::get_json_auth_via(transport, &api.route("/sessions"), auth).await?;
    let mut sessions = Vec::with_capacity(held.len());
    for row in held {
        let mut device = row.name.and_then(|name| open(name, &row.id, key));
        let place = if sessions.is_empty() {
            SessionPlace::Here
        } else {
            SessionPlace::Elsewhere
        };
        if place == SessionPlace::Here && device != Some(this) {
            device = Some(this);
            if let Some(name) = seal(this, &row.id, key) {
                let url = api.route("/sessions/current/name");
                let body = NameRequest { name };
                let named =
                    http::send_json_auth_via(transport, http::Method::Put, &url, &body, auth).await;
                if let Err(e) = named {
                    crate::log::warning!("Sync: this device was not named: {e}");
                }
            }
        }
        sessions.push(OpenSession {
            id: row.id,
            place,
            device,
            signed_in_at: row.signed_in_at,
            last_used_at: row.last_used_at,
        });
    }
    Ok(sessions)
}

/// The address whose deletion ends what `ask` names, or `None` for a list.
fn end_route(ask: SessionAsk) -> Option<http::Url<http::RoutePath>> {
    match ask {
        SessionAsk::List => None,
        SessionAsk::End(session) => Some(format!("/sessions/{session}").into()),
        SessionAsk::EndOthers => Some("/sessions".into()),
    }
}

impl SyncState {
    /// Answers one request about the sessions of the account.
    pub(crate) fn handle_sessions(&self, id: Seq<Request>, ask: SessionAsk) {
        let Some(route) = end_route(ask) else {
            return self.list_sessions(Some(id));
        };
        self.send_bare(id, http::Method::Delete, route, RestEvent::SessionsChanged);
    }

    /// Reads the sessions for `id`. With none, a session that just became
    /// ready names its device, and nobody waits. A worker no event loop runs
    /// reaches no relay.
    pub(crate) fn list_sessions(&self, id: Option<Seq<Request>>) {
        let (Some(tx), Some(seed)) = (self.event_tx.clone(), self.master_seed.as_ref()) else {
            if let Some(id) = id {
                self.reply(
                    id,
                    RestEvent::Sessions {
                        sessions: Vec::new(),
                    },
                );
            }
            return;
        };
        let key = seed.derive_store_key();
        let auth = self.auth_context();
        crate::spawn(async move {
            let read = list_via(&http::Fetch, &auth, &key, this_device()).await;
            if let Some(id) = id {
                let _ = tx.send(match read {
                    Ok(sessions) => SyncEvent::Done {
                        id,
                        evt: RestEvent::Sessions { sessions },
                    },
                    Err(e) => SyncEvent::http_error(id, e),
                });
            }
        });
    }

    /// The user ended this session on another device (`SYNC-384`). The keys
    /// and the tokens leave the memory, and the page is told. The renewal that
    /// was refused erased the kept record already, if it was this session's.
    /// The local store stays, sealed: what it holds and the relay does not is
    /// sent after the next sign-in.
    pub(crate) fn session_ended(&mut self) {
        self.forget_kept_profile();
        self.push_device = None;
        self.handle_logout();
        self.send_to_logic(LogicEvent::Rest {
            id: None,
            evt: RestEvent::SessionEnded,
        });
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sessions_tests.rs"]
mod tests;
