//! The built application, served as a deployment serves it.
//!
//! One static server over the Trunk output. It sets the two headers that make
//! the page cross-origin isolated, without which the Logic thread cannot share
//! the page's memory (`Trunk.toml`, `[serve.headers]`). A path that names no
//! file is answered with the page itself. So a deep link boots the application
//! as it does behind the production server. It also applies the headers file
//! the build writes beside the page, as a deployment's server does. So every
//! answer refuses a frame (`SRV-281`), and the script of each worker carries
//! its policy (`SRV-282`).
//!
//! The server also stands in for the exchange of an identity provider return,
//! which a development relay cannot answer (`provider_exchange`). It steps
//! aside for a relay configured with the belt's provider (`crate::provider`).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::body::Body;
use axum::extract::Request;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderName, HeaderValue, Response, StatusCode, Uri, header};

use crate::relay::Exchange;

/// The headers file the post-build hook writes beside the page
/// (`scripts/trunk_post_build.py`), in the format Netlify and Cloudflare Pages
/// read.
pub const HEADERS_FILE: &str = "_headers";

/// The paths a rule of the headers file covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Paths {
    /// This one path.
    Exact(String),
    /// Every path that starts with this prefix: the rule ended on `*`.
    Under(String),
}

impl Paths {
    fn covers(&self, path: &str) -> bool {
        match self {
            Self::Exact(exact) => path == exact,
            Self::Under(prefix) => path.starts_with(prefix.as_str()),
        }
    }
}

/// One rule of the headers file: the paths it covers, and the headers each of
/// their answers carries.
#[derive(Debug, Clone)]
pub(crate) struct Rule {
    paths: Paths,
    headers: Vec<(HeaderName, HeaderValue)>,
}

/// The rules of a headers file, in file order. A path line starts at the
/// first column; each header line under it is indented and reads
/// `Name: value`. A line that parses as neither fails the test run, so the
/// belt never serves a build under a header it dropped.
pub(crate) fn parse_rules(text: &str) -> Vec<Rule> {
    let mut rules: Vec<Rule> = Vec::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        if line.starts_with(char::is_whitespace) {
            let (name, value) = line
                .trim()
                .split_once(':')
                .unwrap_or_else(|| panic!("a header line with no colon: {line}"));
            let rule = rules
                .last_mut()
                .unwrap_or_else(|| panic!("a header line before any path: {line}"));
            rule.headers.push((
                HeaderName::try_from(name.trim()).expect("a header name"),
                HeaderValue::try_from(value.trim()).expect("a header value"),
            ));
        } else {
            let path = line.trim();
            let paths = path.strip_suffix('*').map_or_else(
                || Paths::Exact(path.to_owned()),
                |prefix| Paths::Under(prefix.to_owned()),
            );
            rules.push(Rule {
                paths,
                headers: Vec::new(),
            });
        }
    }
    rules
}

/// The rules of the headers file of the build in `root`. A build with no such
/// file predates the hook that writes it, and fails the run.
pub(crate) fn read_rules(root: &Path) -> Vec<Rule> {
    let file = root.join(HEADERS_FILE);
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| {
        panic!(
            "no {} in the build: {e}; run `trunk build` again (just test-browser)",
            file.display()
        )
    });
    parse_rules(&text)
}

/// Adds to `resp` the headers of each rule that covers `path`. Two rules may
/// each give a content policy. The answer carries both, and the browser
/// enforces each, as it does behind a server that joins them.
pub(crate) fn apply_rules(rules: &[Rule], path: &str, resp: &mut Response<Body>) {
    let headers = resp.headers_mut();
    for rule in rules.iter().filter(|r| r.paths.covers(path)) {
        for (name, value) in &rule.headers {
            headers.append(name.clone(), value.clone());
        }
    }
}

/// The directory Trunk builds into: `BELT_DIST`, or `dist/` at the workspace
/// root.
pub fn dist_dir() -> PathBuf {
    std::env::var_os("BELT_DIST").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist"),
        PathBuf::from,
    )
}

/// The media type of a built file, by its extension. A module script and the
/// wasm binary must carry theirs, or the browser refuses them.
pub(crate) fn media_type(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("wasm") => "application/wasm",
        Some("css") => "text/css",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// The file `uri` names under `root`, or the page when it names none. A path
/// that climbs out of `root` names none.
pub(crate) fn resolve(root: &Path, uri: &Uri) -> PathBuf {
    let rel = uri.path().trim_start_matches('/');
    let climbs = rel.split('/').any(|seg| seg == "..");
    let file = root.join(rel);
    if rel.is_empty() || climbs || !file.is_file() {
        root.join("index.html")
    } else {
        file
    }
}

async fn answer(root: PathBuf, rules: Arc<Vec<Rule>>, uri: Uri) -> Response<Body> {
    let path = resolve(&root, &uri);
    let mut resp = match tokio::fs::read(&path).await {
        Ok(bytes) => {
            let mut resp = Response::new(Body::from(bytes));
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(media_type(&path)),
            );
            resp
        }
        Err(_) => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::NOT_FOUND;
            resp
        }
    };
    apply_rules(&rules, uri.path(), &mut resp);
    isolate(&mut resp);
    resp
}

/// Sets the two headers that make a page cross-origin isolated, and a worker script with it.
pub(crate) fn isolate(resp: &mut Response<Body>) {
    let headers = resp.headers_mut();
    headers.insert(
        "cross-origin-opener-policy",
        HeaderValue::from_static("same-origin"),
    );
    headers.insert(
        "cross-origin-embedder-policy",
        HeaderValue::from_static("credentialless"),
    );
}

/// The header a reverse proxy overwrites with the address of the client.
pub const FORWARDED_FOR: &str = "x-forwarded-for";

/// An address that stands for one page, as a reverse proxy reports it. Every
/// page connects from the loopback, so the relay would put all of them in one
/// rate-limit bucket. A deployment's proxy gives each client its own address.
pub fn page_address() -> String {
    let [a, b, c, ..] = *uuid::Uuid::new_v4().as_bytes();
    format!("10.{a}.{b}.{}", c.max(1))
}

/// Forwards one `/api` request to the relay at `relay`, and its reply back.
/// It overwrites the forwarded address with `peer`, as a deployment's proxy
/// does.
pub(crate) async fn forward(relay: String, peer: String, req: Request<Body>) -> Response<Body> {
    let (parts, body) = req.into_parts();
    let path = parts.uri.path_and_query().map_or("/", |p| p.as_str());
    let Ok(body) = axum::body::to_bytes(body, 64 << 20).await else {
        return status(StatusCode::PAYLOAD_TOO_LARGE);
    };
    let mut headers = parts.headers;
    headers.remove(header::HOST);
    if let Ok(value) = HeaderValue::from_str(&peer) {
        headers.insert(FORWARDED_FOR, value);
    }
    let sent = relay_client()
        .request(parts.method, format!("{relay}{path}"))
        .headers(headers)
        .body(body)
        .send()
        .await;
    let Ok(reply) = sent else {
        return status(StatusCode::BAD_GATEWAY);
    };
    let code = reply.status();
    let headers = reply.headers().clone();
    let bytes = reply.bytes().await.unwrap_or_default();
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = code;
    *resp.headers_mut() = headers;
    resp.headers_mut().remove(header::TRANSFER_ENCODING);
    resp
}

/// The client the forwarding uses: local, so no proxy stands between.
fn relay_client() -> reqwest::Client {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .no_proxy()
                .build()
                .expect("an HTTP client")
        })
        .clone()
}

fn status(code: StatusCode) -> Response<Body> {
    let mut resp = Response::new(Body::empty());
    *resp.status_mut() = code;
    resp
}

/// Joins the page's socket to one opened on the relay, frame for frame. The
/// socket carries no credential in its request (`SYNC-061`), so the frames are
/// all there is to carry.
pub(crate) async fn join_socket(page: WebSocket, relay: String, peer: String, path: String) {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message as Up;
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let url = format!("{}{path}", relay.replacen("http", "ws", 1));
    let Ok(mut request) = url.into_client_request() else {
        return;
    };
    if let Ok(value) = peer.parse() {
        request.headers_mut().insert(FORWARDED_FOR, value);
    }
    let Ok((upstream, _)) = tokio_tungstenite::connect_async(request).await else {
        return;
    };
    let (mut up_tx, mut up_rx) = upstream.split();
    let (mut page_tx, mut page_rx) = page.split();
    let to_relay = async {
        while let Some(Ok(msg)) = page_rx.next().await {
            let msg = match msg {
                Message::Text(t) => Up::text(t.as_str()),
                Message::Binary(b) => Up::Binary(b),
                Message::Ping(_) | Message::Pong(_) => continue,
                Message::Close(_) => break,
            };
            if up_tx.send(msg).await.is_err() {
                break;
            }
        }
        let _ = up_tx.close().await;
    };
    let to_page = async {
        while let Some(Ok(msg)) = up_rx.next().await {
            let msg = match msg {
                Up::Text(t) => Message::Text(t.as_str().into()),
                Up::Binary(b) => Message::Binary(b),
                // The code of the relay says why it closes: a refused
                // session renews its token, any other reconnects.
                Up::Close(Some(frame)) => {
                    let frame = axum::extract::ws::CloseFrame {
                        code: frame.code.into(),
                        reason: frame.reason.as_str().into(),
                    };
                    let _ = page_tx.send(Message::Close(Some(frame))).await;
                    break;
                }
                Up::Close(None) => break,
                _ => continue,
            };
            if page_tx.send(msg).await.is_err() {
                break;
            }
        }
        let _ = page_tx.close().await;
    };
    tokio::join!(to_relay, to_page);
}

/// The path of the provider exchange the belt stands in for.
const PROVIDER_EXCHANGE: &str = "/api/auth/google/callback";

/// The belt's stand-in for the exchange of an identity provider return.
///
/// A development relay holds no provider, so no page reaches the faces of a
/// provider account through it. The stand-in reads the code of the return as
/// the name of the person. It signs that name in through the relay's
/// development sign-in, with no key. The relay then holds an account that owes
/// its keys, as a provider account does before its key setup (`SRV-319`). A
/// later return under the same name finds the keys that account stored.
///
/// The
/// stand-in answers as the relay's exchange answers, with the account, its
/// address and the pair. The page then reads the keys from the relay itself,
/// so it shows the setup or the unlock face of a real account (`CHROME-097`).
async fn provider_exchange(relay: String, peer: String, req: Request<Body>) -> Response<Body> {
    let Ok(sent) = axum::body::to_bytes(req.into_body(), 1 << 20).await else {
        return status(StatusCode::PAYLOAD_TOO_LARGE);
    };
    let typed: serde_json::Value = serde_json::from_slice(&sent).unwrap_or_default();
    let Some(name) = typed["code"].as_str().map(str::to_owned) else {
        return status(StatusCode::UNAUTHORIZED);
    };
    let sign_in = serde_json::json!({ "username": name }).to_string();
    let Ok(dev) = axum::http::Request::builder()
        .method(axum::http::Method::POST)
        .uri("/api/auth/dev/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(sign_in))
    else {
        return status(StatusCode::INTERNAL_SERVER_ERROR);
    };
    let resp = forward(relay, peer, dev).await;
    let (parts, body) = resp.into_parts();
    let answered = axum::body::to_bytes(body, 1 << 20)
        .await
        .unwrap_or_default();
    let Ok(serde_json::Value::Object(mut account)) =
        serde_json::from_slice::<serde_json::Value>(&answered)
    else {
        return Response::from_parts(parts, Body::from(answered));
    };
    if !parts.status.is_success() {
        return Response::from_parts(parts, Body::from(answered));
    }
    account.insert("email".into(), format!("{name}@dev.local").into());
    let mut resp = Response::new(Body::from(serde_json::Value::Object(account).to_string()));
    resp.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    resp
}

/// Every `/api` path a page of this process asked, in order. A test reads from them an
/// identifier the page shows no element for, such as the channel it opened.
static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

fn record(path: &str) {
    if let Ok(mut asked) = ASKED.lock() {
        asked.push(path.to_owned());
    }
}

/// The `/api` paths the pages of this process asked so far.
pub fn asked() -> Vec<String> {
    ASKED.lock().map(|a| a.clone()).unwrap_or_default()
}

/// Serves `root` on a free local port, for as long as the test runs, and
/// answers the origin. Every `/api` path goes to the relay at `relay`, from
/// an address of its own. Under [`Exchange::StandIn`] the server answers the
/// exchange of a provider return itself.
pub async fn spawn(root: PathBuf, relay: String, exchange: Exchange) -> String {
    spawn_over(root, relay, exchange, &Link::default()).await
}

/// The sockets between one page and its relay, which a test cuts and mends.
/// The other requests of the page go through a cut link: a person who signs
/// in under one has a session, and no socket.
#[derive(Debug, Clone, Default)]
pub struct Link(tokio::sync::watch::Sender<Wire>);

/// What a [`Link`] does with the sockets.
#[derive(Debug, Clone, Copy, Default)]
struct Wire {
    cut: bool,
    /// The end of the path whose request cuts the link.
    at: Option<&'static str>,
}

impl Link {
    /// Drops the open sockets, and each socket the page opens from now on.
    pub fn cut(&self) {
        self.0.send_modify(|wire| wire.cut = true);
    }

    /// Cuts the link at the first request whose path ends with `path`, before
    /// the relay reads it. So the page gets the answer and says no more.
    pub fn cut_at(&self, path: &'static str) {
        self.0.send_modify(|wire| wire.at = Some(path));
    }

    /// Whether the sockets are dropped now.
    pub fn is_cut(&self) -> bool {
        self.0.borrow().cut
    }

    /// The page asks `path`.
    fn asked(&self, path: &str) {
        self.0.send_if_modified(|wire| {
            let cuts = wire.at.is_some_and(|at| path.ends_with(at));
            wire.cut |= cuts;
            cuts
        });
    }

    /// Lets the next socket of the page through.
    pub fn mend(&self) {
        self.0.send_replace(Wire::default());
    }

    /// Runs `socket` until it ends or the link is cut.
    async fn carry(&self, socket: impl Future<Output = ()>) {
        let mut cut = self.0.subscribe();
        tokio::select! {
            biased;
            _ = cut.wait_for(|wire| wire.cut) => {}
            () = socket => {}
        }
    }
}

/// [`spawn`], with the sockets of the page over `link`.
pub async fn spawn_over(root: PathBuf, relay: String, exchange: Exchange, link: &Link) -> String {
    assert!(
        root.join("index.html").is_file(),
        "no build in {}: run `trunk build` first (just test-browser)",
        root.display()
    );
    let rules = Arc::new(read_rules(&root));
    let peer = page_address();
    let ws_relay = relay.clone();
    let ws_peer = peer.clone();
    let (call_relay, call_peer) = (relay.clone(), peer.clone());
    let (ws_link, call_link, link) = (link.clone(), link.clone(), link.clone());
    let app = axum::Router::new()
        .route(
            "/api/ws",
            axum::routing::get(move |ws: WebSocketUpgrade| {
                let relay = ws_relay.clone();
                let peer = ws_peer.clone();
                let link = ws_link.clone();
                async move {
                    ws.on_upgrade(move |page| async move {
                        link.carry(join_socket(page, relay, peer, "/api/ws".into()))
                            .await;
                    })
                }
            }),
        )
        // The call socket of a call, a socket of its own on the relay (`SRV-049`).
        .route(
            "/api/calls/{call}/socket",
            axum::routing::get(move |ws: WebSocketUpgrade, uri: Uri| {
                let relay = call_relay.clone();
                let peer = call_peer.clone();
                let path = uri.path().to_owned();
                // A test reads that a page opened no call socket (`CALL-076`).
                record(&path);
                let link = call_link.clone();
                async move {
                    ws.on_upgrade(move |page| async move {
                        link.carry(join_socket(page, relay, peer, path)).await;
                    })
                }
            }),
        )
        .fallback(move |req: Request<Body>| {
            let root = root.clone();
            let rules = Arc::clone(&rules);
            let relay = relay.clone();
            let peer = peer.clone();
            let link = link.clone();
            async move {
                let path = req.uri().path().to_owned();
                if path == PROVIDER_EXCHANGE && exchange == Exchange::StandIn {
                    record(&path);
                    provider_exchange(relay, peer, req).await
                } else if path.starts_with("/api/") {
                    record(&path);
                    link.asked(&path);
                    forward(relay, peer, req).await
                } else {
                    answer(root, rules, req.uri().clone()).await
                }
            }
        });
    let listener = tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], 0)))
        .await
        .expect("bind the belt's server");
    let addr = listener.local_addr().expect("the server's address");
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    format!("http://{addr}")
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "serve_tests.rs"]
mod tests;
