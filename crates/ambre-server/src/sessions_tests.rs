//! The life of a session against the database tier: its list, its end, its
//! races and its migration.

use super::*;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tower::ServiceExt;

use ambre_core::{Bounded, FixedBytes, PublicKey, Sec, TimeSpan};
use ambre_protocol::ws::{CloseCode, RelayClose, WsClientMsg, encode_client_msg};

use crate::test_helpers::{create_test_user, test_app_state};

/// How soon a socket must close once its session ended: "within seconds".
const SOON: Duration = Duration::from_secs(5);

/// The served table, with the document socket it holds.
fn router(state: &Arc<AppState>) -> Router {
    Router::new()
        .nest("/api", crate::routes::api_router(Arc::clone(state)))
        .with_state(Arc::clone(state))
}

/// One device of an account: its two tokens and the relay it talks to.
pub(crate) struct Device {
    pub(crate) app: Router,
    pub(crate) access: String,
    pub(crate) refresh: String,
}

impl Device {
    async fn signed_in(state: &Arc<AppState>, user: Id<User>) -> Self {
        Self::signed_in_under(state, user, key()).await
    }

    /// A device whose token carries the signing key `signing`.
    pub(crate) async fn signed_in_under(
        state: &Arc<AppState>,
        user: Id<User>,
        signing: FixedBytes<PublicKey>,
    ) -> Self {
        let pair = open(state, user, Some(signing)).await.unwrap();
        Self {
            app: router(state),
            access: pair.access_token.secret().expose().to_owned(),
            refresh: pair.refresh_token.secret().expose().to_owned(),
        }
    }

    /// The status of the answer, and its body.
    pub(crate) async fn send(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let (status, bytes) = self.send_raw(method, uri, body).await;
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    /// [`Self::send`], for an answer that is no JSON.
    pub(crate) async fn send_raw(
        &self,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, axum::body::Bytes) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header("authorization", format!("Bearer {}", self.access));
        // As the client does: a request with no body names no type.
        let mut request = match body {
            Some(body) => request
                .header("content-type", "application/json")
                .body(Body::from(body.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        // The limiter counts per peer, so each request comes from its own.
        let [a, b, c, ..] = *uuid::Uuid::new_v4().as_bytes();
        let peer = std::net::SocketAddr::from(([10, a, b, c], 0));
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(peer));
        let answer = self.app.clone().oneshot(request).await.unwrap();
        let status = answer.status();
        let bytes = axum::body::to_bytes(answer.into_body(), 1 << 16)
            .await
            .unwrap();
        (status, bytes)
    }

    /// Renews the pair, and answers the status and the refusal code.
    pub(crate) async fn renew(&mut self) -> (StatusCode, String) {
        let body = json!({ "refresh_token": self.refresh });
        let (status, answer) = self
            .send(Method::POST, "/api/auth/refresh", Some(body))
            .await;
        if status == StatusCode::OK {
            self.access = answer["access_token"].as_str().unwrap().to_owned();
            self.refresh = answer["refresh_token"].as_str().unwrap().to_owned();
        }
        (status, code_of(&answer))
    }

    /// The list of the relay. A field it leaves empty is absent.
    async fn list(&self) -> Value {
        let (status, list) = self.send_raw(Method::GET, "/api/sessions", None).await;
        assert_eq!(status, StatusCode::OK, "{list:?}");
        let rows: Vec<ambre_protocol::sessions::SessionRow> = postcard::from_bytes(&list).unwrap();
        let shown = |row: &ambre_protocol::sessions::SessionRow| {
            let mut shown = json!({ "id": row.id.to_string(), "last_used_at": row.last_used_at });
            if let Some(name) = &row.name {
                shown["name"] = json!(name);
            }
            if let Some(at) = row.signed_in_at {
                shown["signed_in_at"] = json!(at);
            }
            shown
        };
        rows.iter().map(shown).collect()
    }

    /// The id of this device's own session.
    async fn id(&self) -> String {
        self.list().await[0]["id"].as_str().unwrap().to_owned()
    }

    async fn end(&self, session: &str) -> (StatusCode, String) {
        let uri = format!("/api/sessions/{session}");
        let (status, answer) = self.send(Method::DELETE, &uri, None).await;
        (status, code_of(&answer))
    }

    async fn end_others(&self) -> StatusCode {
        self.send(Method::DELETE, "/api/sessions", None).await.0
    }
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// A document socket of `device`, authenticated.
async fn socket(device: &Device) -> Socket {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = device.app.clone();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let (mut socket, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/ws"))
        .await
        .unwrap();
    let first = encode_client_msg(&WsClientMsg::Authenticate {
        token: ambre_core::Credential::new(device.access.clone()),
    });
    socket
        .send(WsMessage::Binary(first.into_bytes().into()))
        .await
        .unwrap();
    socket
}

/// The code of the close frame `socket` receives within `wait`.
async fn close_code(socket: &mut Socket, wait: Duration) -> Option<Bounded<CloseCode>> {
    tokio::time::timeout(wait, async {
        loop {
            match socket.next().await {
                Some(Ok(WsMessage::Close(frame))) => {
                    return Bounded::<CloseCode>::new(u16::from(frame?.code));
                }
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return None,
            }
        }
    })
    .await
    .ok()
    .flatten()
}

fn key() -> FixedBytes<PublicKey> {
    FixedBytes::from_array([3; 32])
}

fn code_of(answer: &Value) -> String {
    answer["error"].as_str().unwrap_or_default().to_owned()
}

fn ended() -> (StatusCode, String) {
    (StatusCode::UNAUTHORIZED, "SESSION_ENDED".to_owned())
}

/// A refresh record as a relay before this story wrote it: with no session.
async fn legacy_device(state: &Arc<AppState>, user: Id<User>) -> Device {
    let refresh = uuid::Uuid::new_v4().to_string();
    redis_ops::refresh_create(
        &state.redis,
        &ambre_core::Credential::new(refresh.clone()),
        &RefreshData {
            user_id: user,
            signing_pubkey: Some(key()),
            session: None,
        },
        TimeSpan::<Sec>::new(600),
    )
    .await
    .unwrap();
    Device {
        app: router(state),
        access: String::new(),
        refresh,
    }
}

/// `SRV-465`: the list names each open session of the caller and no other's.
/// It marks the one that asks, and cuts both times to the hour. A renewal
/// keeps the session it renews.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_user_lists_their_own_open_sessions(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let bob = create_test_user(&pool, "bob@ambre.app").await;
    let mut laptop = Device::signed_in(&state, alice).await;
    let phone = Device::signed_in(&state, alice).await;
    let stranger = Device::signed_in(&state, bob).await;

    let before = laptop.id().await;
    assert_eq!(laptop.renew().await.0, StatusCode::OK);
    let list = laptop.list().await;
    assert_eq!(list[0]["id"], before.as_str(), "a renewal kept its session");
    let sessions = list.as_array().unwrap();
    let mut ids: Vec<_> = sessions.iter().map(|s| s["id"].as_str().unwrap()).collect();
    ids.sort_unstable();
    let phone_id = phone.id().await;
    let mut expected = [before.as_str(), phone_id.as_str()];
    expected.sort_unstable();
    assert_eq!(ids, expected);
    for session in sessions {
        for time in ["signed_in_at", "last_used_at"] {
            let ms = session[time].as_u64().unwrap();
            assert_eq!(ms % 3_600_000, 0, "{time} is cut to the hour");
        }
        assert!(session.get("name").is_none(), "no device named itself yet");
    }
    assert_eq!(
        stranger.end(&before).await,
        (StatusCode::NOT_FOUND, "NOT_FOUND".to_owned()),
        "a session of another account"
    );
    assert_eq!(laptop.renew().await.0, StatusCode::OK);
}

/// `ZK-072`: the relay keeps the sealed name of a device as it came, and
/// refuses any other length. Its table has no column for an address or an
/// agent.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_relay_keeps_a_sealed_name_and_nothing_else_of_a_device(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let sealed = ambre_core::Encoded::<ambre_core::SealedDevice>::new(vec![7; 43]).to_base64();
    let clear = ambre_core::Encoded::<ambre_core::SealedDevice>::new(b"Firefox".to_vec());
    let uri = "/api/sessions/current/name";

    let body = json!({ "name": clear.to_base64() });
    let (refused, _) = laptop.send(Method::PUT, uri, Some(body)).await;
    assert!(refused.is_client_error(), "{refused}");
    let (stored, _) = laptop
        .send(Method::PUT, uri, Some(json!({ "name": sealed })))
        .await;
    assert_eq!(stored, StatusCode::NO_CONTENT);
    assert_eq!(laptop.list().await[0]["name"], sealed.as_str());

    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns \
         WHERE table_name = 'sessions' ORDER BY column_name",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        columns,
        [
            "id",
            "last_used_at",
            "name_sealed",
            "signed_in_at",
            "user_id"
        ]
    );
}

/// `SRV-009`: a refresh token renews once. The second use is refused, and
/// the session the first one renewed lives on.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_replayed_refresh_token_is_refused(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let mut device = Device::signed_in(&state, alice).await;
    let spent = device.refresh.clone();
    assert_eq!(device.renew().await.0, StatusCode::OK);

    let fresh = std::mem::replace(&mut device.refresh, spent);
    let (status, code) = device.renew().await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(code, "UNAUTHORIZED");

    device.refresh = fresh;
    assert_eq!(device.renew().await.0, StatusCode::OK);
}

/// `SRV-466`: a device that was offline when it was ended is refused at its
/// next renewal, under a code of its own. Every later one is refused too.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_ended_offline_device_is_refused_when_it_returns(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let mut laptop = Device::signed_in(&state, alice).await;
    let mut offline = Device::signed_in(&state, alice).await;
    let target = offline.id().await;

    assert_eq!(laptop.end(&target).await.0, StatusCode::NO_CONTENT);
    assert_eq!(offline.renew().await, ended());
    let (again, _) = offline.renew().await;
    assert_eq!(again, StatusCode::UNAUTHORIZED);
    assert_eq!(laptop.renew().await.0, StatusCode::OK);
    assert_eq!(laptop.list().await.as_array().unwrap().len(), 1);
}

/// `SRV-467`: the end of a session closes its open document socket within
/// seconds, under the code of a refused session. The access token it holds is
/// still valid and opens no other socket. The socket of the device that ended
/// it stays open.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_end_closes_the_open_socket_of_the_session(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let phone = Device::signed_in(&state, alice).await;
    let mut mine = socket(&laptop).await;
    let mut theirs = socket(&phone).await;
    assert!(
        close_code(&mut theirs, Duration::from_millis(500))
            .await
            .is_none()
    );

    assert_eq!(laptop.end_others().await, StatusCode::NO_CONTENT);
    let refused = Some(Bounded::<CloseCode>::UNAUTHORIZED);
    assert_eq!(close_code(&mut theirs, SOON).await, refused);
    let mut reopened = socket(&phone).await;
    assert_eq!(close_code(&mut reopened, SOON).await, refused);

    // The other socket still answers a ping.
    mine.send(WsMessage::Ping(Vec::new().into())).await.unwrap();
    let pong = tokio::time::timeout(SOON, mine.next()).await.unwrap();
    assert!(matches!(pong, Some(Ok(WsMessage::Pong(_)))), "{pong:?}");
}

/// `SRV-468`: a sign-out ends its session and closes its open socket, with no
/// wait for the expiry of the token.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_sign_out_closes_the_sockets_of_its_session(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let phone = Device::signed_in(&state, alice).await;
    let mut open = socket(&phone).await;
    assert!(
        close_code(&mut open, Duration::from_millis(500))
            .await
            .is_none()
    );

    let body = json!({ "refresh_token": phone.refresh });
    let (status, _) = phone
        .send(Method::POST, "/api/auth/logout", Some(body))
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        close_code(&mut open, SOON).await,
        Some(Bounded::<CloseCode>::UNAUTHORIZED)
    );
    assert_eq!(laptop.list().await.as_array().unwrap().len(), 1);
}

/// `SRV-469`: whatever the order of a renewal and of the end it races, the
/// session is over. The pair the renewal may have won renews nothing and
/// opens no socket.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_renewal_that_races_the_end_leaves_no_live_session(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    // An account per round, since the relay counts renewals by account.
    for round in 0..20 {
        let alice = create_test_user(&pool, &format!("alice{round}@ambre.app")).await;
        let laptop = Device::signed_in(&state, alice).await;
        let mut racer = Device::signed_in(&state, alice).await;
        let target = racer.id().await;
        let ((renewed, _), (done, _)) = tokio::join!(racer.renew(), laptop.end(&target));
        assert_eq!(done, StatusCode::NO_CONTENT);
        let (after, code) = racer.renew().await;
        assert_eq!(after, StatusCode::UNAUTHORIZED);
        if renewed == StatusCode::OK {
            assert_eq!(code, "SESSION_ENDED");
            let (listed, _) = racer.send(Method::GET, "/api/sessions", None).await;
            assert_eq!(listed, StatusCode::UNAUTHORIZED);
        }
    }
    // The order the race above may miss: the end lands after the renewal read
    // the session, and before it mints.
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let mut late = Device::signed_in(&state, alice).await;
    let target = late.id().await;
    let token = ambre_core::Credential::new(late.refresh.clone());
    let (data, session) = renew(&state, &token).await.unwrap();
    assert_eq!(laptop.end(&target).await.0, StatusCode::NO_CONTENT);
    let pair = crate::auth::mint_pair(&state, data.user_id, data.signing_pubkey, session)
        .await
        .unwrap();
    late.access = pair.access_token.secret().expose().to_owned();
    late.refresh = pair.refresh_token.secret().expose().to_owned();
    let mut refused = socket(&late).await;
    assert_eq!(
        close_code(&mut refused, SOON).await,
        Some(Bounded::<CloseCode>::UNAUTHORIZED)
    );
    assert_eq!(late.renew().await, ended());
}

/// `SRV-470`: two devices that end each other at the same instant leave one of
/// them signed in, never none and never both.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn two_devices_that_end_each_other_leave_one(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    // An account per round, since the relay counts renewals by account.
    for round in 0..20 {
        let alice = create_test_user(&pool, &format!("alice{round}@ambre.app")).await;
        let mut one = Device::signed_in(&state, alice).await;
        let mut two = Device::signed_in(&state, alice).await;
        let (first, second) = (one.id().await, two.id().await);
        let (a, b) = if round % 2 == 0 {
            let ((a, _), (b, _)) = tokio::join!(one.end(&second), two.end(&first));
            (a, b)
        } else {
            tokio::join!(one.end_others(), two.end_others())
        };
        let mut answers = [a, b];
        answers.sort_unstable();
        assert_eq!(
            answers,
            [StatusCode::NO_CONTENT, StatusCode::UNAUTHORIZED],
            "round {round}"
        );
        let alive = [one.renew().await.0, two.renew().await.0];
        let left = alive.iter().filter(|s| **s == StatusCode::OK).count();
        assert_eq!(left, 1, "round {round}: {alive:?}");
    }
}

/// `SRV-471`: a session older than the table is adopted at its first renewal,
/// with no name and no time of sign-in, and once. The end of all the others
/// refuses the ones that did not renew yet, which no list shows.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_session_older_than_the_list_is_adopted_or_ended(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let mut old = legacy_device(&state, alice).await;
    let mut unseen = legacy_device(&state, alice).await;

    assert_eq!(old.renew().await.0, StatusCode::OK);
    assert_eq!(old.renew().await.0, StatusCode::OK);
    let list = old.list().await;
    let sessions = list.as_array().unwrap();
    assert_eq!(sessions.len(), 1, "one session for two renewals: {list}");
    assert!(sessions[0].get("name").is_none());
    assert!(sessions[0].get("signed_in_at").is_none());
    assert!(sessions[0]["last_used_at"].as_u64().is_some());

    assert_eq!(old.end_others().await, StatusCode::NO_CONTENT);
    assert_eq!(unseen.renew().await, ended());
    assert_eq!(old.renew().await.0, StatusCode::OK);
    let mut fresh = Device::signed_in(&state, alice).await;
    assert_eq!(fresh.renew().await.0, StatusCode::OK, "a later sign-in");
    assert_eq!(old.list().await.as_array().unwrap().len(), 2);
}

/// `PUSH-029`: the push subscription of a session goes with it, and the ended
/// device cannot store another under the access token it still holds.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_push_subscription_goes_with_its_session(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let phone = Device::signed_in(&state, alice).await;
    let id_of =
        |text: String| Id::<Session>::from_uuid(ambre_core::Uuid::parse_str(&text).unwrap());
    let (kept, gone) = (id_of(laptop.id().await), id_of(phone.id().await));
    let subscribe = |session: Option<Id<Session>>, endpoint: &'static str| {
        let pool = pool.clone();
        async move { db::subscribe_device(&pool, &alice, session.as_ref(), endpoint).await }
    };
    subscribe(Some(kept), "https://push.example/kept")
        .await
        .unwrap();
    subscribe(Some(gone), "https://push.example/gone")
        .await
        .unwrap();
    // A subscription stored before the table names no session.
    subscribe(None, "https://push.example/unnamed")
        .await
        .unwrap();
    let endpoints = || {
        sqlx::query_scalar::<_, String>("SELECT endpoint FROM push_subscriptions ORDER BY endpoint")
            .fetch_all(&pool)
    };

    assert_eq!(
        laptop.end(&gone.to_string()).await.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        endpoints().await.unwrap(),
        ["https://push.example/kept", "https://push.example/unnamed"]
    );
    let refused = subscribe(Some(gone), "https://push.example/gone").await;
    assert!(
        matches!(refused, Err(AppError::SessionEnded)),
        "{refused:?}"
    );
    assert_eq!(laptop.end_others().await, StatusCode::NO_CONTENT);
    assert_eq!(endpoints().await.unwrap(), ["https://push.example/kept"]);
}

/// `SRV-472`: a session no refresh token can still renew leaves the list at
/// once and the table at the next pass. A session in use stays.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_expired_session_leaves_the_list_and_the_table(pool: sqlx::PgPool) {
    let state = test_app_state(pool.clone()).await;
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    let laptop = Device::signed_in(&state, alice).await;
    let old = Device::signed_in(&state, alice).await;
    let id = uuid::Uuid::parse_str(&old.id().await).unwrap();
    let age = |hours: f64| {
        sqlx::query(
            "UPDATE sessions SET last_used_at = now() - make_interval(secs => $2) WHERE id = $1",
        )
        .bind(id)
        .bind(state.config.refresh_ttl.get() as f64 + hours * 3600.0)
        .execute(&pool)
    };
    let rows = || sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sessions").fetch_one(&pool);

    // Its last token may still live: the row was cut to the hour.
    age(0.5).await.unwrap();
    purge_expired(&state).await;
    assert_eq!(laptop.list().await.as_array().unwrap().len(), 2);
    age(1.1).await.unwrap();
    assert_eq!(laptop.list().await.as_array().unwrap().len(), 1);
    assert_eq!(rows().await.unwrap(), 2);
    purge_expired(&state).await;
    assert_eq!(rows().await.unwrap(), 1);
}

/// `SRV-471`: the migration runs on a relay that holds accounts and push
/// subscriptions. Each row stays, and its subscription names no session.
#[sqlx::test(migrations = false)]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn the_sessions_migration_keeps_the_rows_of_a_running_relay(pool: sqlx::PgPool) {
    const THIS: i64 = 20_261_225_120_000;
    let all = sqlx::migrate!("./migrations");
    let (before, after): (Vec<_>, Vec<_>) = all.iter().partition(|m| m.version < THIS);
    assert!(after.iter().any(|m| m.version == THIS));
    for migration in before {
        sqlx::raw_sql(&migration.sql).execute(&pool).await.unwrap();
    }
    let alice = create_test_user(&pool, "alice@ambre.app").await;
    sqlx::query("INSERT INTO push_subscriptions (id, user_id, endpoint) VALUES ($1, $2, 'e')")
        .bind(uuid::Uuid::now_v7())
        .bind(db::id_to_uuid(alice))
        .execute(&pool)
        .await
        .unwrap();
    for migration in after {
        sqlx::raw_sql(&migration.sql).execute(&pool).await.unwrap();
    }
    let kept: (String, Option<uuid::Uuid>) =
        sqlx::query_as("SELECT endpoint, session_id FROM push_subscriptions")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, ("e".to_owned(), None));
    assert!(db::get_user(&pool, &alice).await.unwrap().is_some());
}
