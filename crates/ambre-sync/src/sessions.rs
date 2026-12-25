//! The open sessions of the account (`ambre-spec-session.md` section 3).
//!
//! The device names itself: its browser and its system, two bytes sealed
//! under the store key of the account. The relay stores the seal and reads
//! nothing of it (`ZK-072`). The seal binds the session it names, so the relay
//! cannot show the name of one device on another (`SYNC-383`).

use ambre_bus::{
    ApiRequest, Browser, DeviceName, LogicEvent, OpenSession, Request, RestEvent, Seq, SessionAsk,
    SessionPlace, System,
};
use ambre_core::id::{Id, Session};
use ambre_core::{Aad, Confidential, Encoded, Instant, Payload, Plaintext, Relayed, SealedDevice};
use ambre_crypto::aead::{open_row, seal_row};
use ambre_crypto::keys::StoreKey;

use crate::http::{self, AuthContext, HttpError};
use crate::state::SyncState;

/// One session of `GET /api/sessions`.
#[derive(serde::Deserialize)]
struct SessionJson {
    #[serde(with = "ambre_core::serde_id::text")]
    id: Id<Session>,
    name: Option<Encoded<SealedDevice>>,
    signed_in_at: Option<Instant<Relayed>>,
    last_used_at: Instant<Relayed>,
}

/// `GET /api/sessions`.
#[derive(serde::Deserialize)]
struct SessionsResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    current: Id<Session>,
    sessions: Vec<SessionJson>,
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
    Some(Encoded::new(sealed.ok()?.into_bytes()))
}

/// The name the relay holds for `session`. A name another key or another
/// session sealed opens as none, and so does a member of a later client.
fn open(
    sealed: Encoded<SealedDevice>,
    session: &Id<Session>,
    key: &StoreKey,
) -> Option<DeviceName> {
    let row = Payload::new(sealed.into_bytes());
    let name = open_row(&row, &context(session), key).ok()?;
    let [browser, system] = name.secret().expose().as_slice() else {
        return None;
    };
    Some(DeviceName {
        browser: *Browser::ALL.get(usize::from(*browser))?,
        system: *System::ALL.get(usize::from(*system))?,
    })
}

/// The device `agent` describes. Each browser also writes the names of the
/// ones it descends from, so the first that matches wins.
fn device_of(agent: &str) -> DeviceName {
    const BROWSERS: [(&str, Browser); 9] = [
        ("Edg", Browser::Edge),
        ("OPR/", Browser::Opera),
        ("SamsungBrowser", Browser::Samsung),
        ("Firefox/", Browser::Firefox),
        ("FxiOS", Browser::Firefox),
        ("CriOS", Browser::Chrome),
        ("Chrome/", Browser::Chrome),
        ("Safari/", Browser::Safari),
        ("", Browser::Other),
    ];
    const SYSTEMS: [(&str, System); 8] = [
        ("Android", System::Android),
        ("iPhone", System::Ios),
        ("iPad", System::Ios),
        ("CrOS", System::ChromeOs),
        ("Windows", System::Windows),
        ("Mac OS", System::MacOs),
        ("Linux", System::Linux),
        ("", System::Other),
    ];
    fn first<T: Copy>(agent: &str, marks: &[(&str, T)], other: T) -> T {
        marks
            .iter()
            .find(|(mark, _)| agent.contains(mark))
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

/// Carries out `ask`, then reads the list. The device names itself when the
/// relay holds no name of it, or another one (`SYNC-382`). The name is no part
/// of the answer: a relay that refuses it still answers the list.
async fn answer_via(
    transport: &impl http::Transport,
    auth: &AuthContext,
    key: &StoreKey,
    this: DeviceName,
    ask: SessionAsk,
) -> Result<Vec<OpenSession>, HttpError> {
    let api = auth.api_root();
    let ended = match ask {
        SessionAsk::List => Ok(()),
        SessionAsk::End(session) => {
            let url = api.route(format!("/sessions/{session}"));
            http::delete_auth_via(transport, &url, auth).await
        }
        SessionAsk::EndOthers => {
            http::delete_auth_via(transport, &api.route("/sessions"), auth).await
        }
    };
    match ended {
        // Another device ended it first: the list says so.
        Err(e) if e.is_not_found() => {}
        ended => ended?,
    }
    let held: SessionsResponse =
        http::get_json_auth_via(transport, &api.route("/sessions"), auth).await?;
    let mut sessions = Vec::with_capacity(held.sessions.len());
    for row in held.sessions {
        let mut device = row.name.and_then(|name| open(name, &row.id, key));
        let place = if row.id == held.current {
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

impl SyncState {
    /// Answers one request about the sessions of the account. With no `id`,
    /// a session that just became ready names its device, and nobody waits.
    pub(crate) fn handle_sessions(&self, id: Option<Seq<Request>>, ask: SessionAsk) {
        let logic_tx = self.logic_tx.clone();
        let Some(seed) = self.master_seed.as_ref() else {
            let _ = logic_tx.send(LogicEvent::ApiError {
                id,
                request: ApiRequest::Sessions,
                failure: ambre_core::ApiFailure::Local(ambre_core::LocalFailure::SessionLocked),
            });
            return;
        };
        let key = seed.derive_store_key();
        let auth = self.auth_context();
        crate::spawn(async move {
            let answer = answer_via(&http::Fetch, &auth, &key, this_device(), ask).await;
            let event = match answer {
                Ok(sessions) => LogicEvent::Rest {
                    id,
                    evt: RestEvent::Sessions { sessions },
                },
                Err(e) => {
                    crate::log::warning!("Sync: the sessions were not read: {e}");
                    LogicEvent::ApiError {
                        id,
                        request: ApiRequest::Sessions,
                        failure: e.failure(),
                    }
                }
            };
            if id.is_some() {
                let _ = logic_tx.send(event);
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
