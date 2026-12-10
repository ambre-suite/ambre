//! The call proofs on a receiver of real hardware (`ambre-spec-call-proofs.md`).
//!
//! One run starts the relay and the SFU, and a proof host in front of them. The host serves the
//! application, built under the cargo profile of the release, to the receiver under test. That
//! receiver is a phone on the network, or a Chrome with its GPU on this desktop. It injects one
//! probe script into the page, and starts the call worker through a timer script
//! (`proof/probe.js`, `proof/call_shim.js`). The shipped code runs unchanged: the scripts read it
//! and post what they read to the host.
//!
//! Headless Chrome pages on this machine are the senders. Each is a member of one channel,
//! signed in through the relay, in one video call with a fake camera. They seal through their
//! own call worker, so the receiver opens real sealed chunks.
//!
//! The run measures in phases, then prints each figure against its threshold with a verdict.
//! No CI job runs it: `just call-proof-android`, `just call-proof-ios` and
//! `just call-proof-desktop` run it by hand.

use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::body::Body;
use axum::extract::Request;
use axum::extract::ws::WebSocketUpgrade;
use axum::http::{HeaderValue, Response, StatusCode, Uri, header};
use serde_json::{Value, json};

use crate::serve;

/// The figures a run measures, each judged against its threshold.
mod figures;

pub use figures::{
    Figure, Sizes, Verdict, Window, chunk_figures, date, echo_figure, paint_figures, seal_figures,
    table, video_figures,
};

/// The probe of the page, injected as its first script.
const PROBE: &str = include_str!("proof/probe.js");

/// The timer of the call worker, imported before the shipped loader.
const SHIM: &str = include_str!("proof/call_shim.js");

/// The script the probe starts as the call worker: the timer, then the shipped loader it names.
/// It is served at the root, beside the loader, so the loader finds its files where Trunk put
/// them. It imports a loader of this origin alone.
const WRAPPER: &str = "importScripts('/proof/call-shim.js');\n\
const loader = new URLSearchParams(self.location.search).get('loader') || '';\n\
if (!loader.startsWith('/') || loader.startsWith('//')) throw new Error('loader: ' + loader);\n\
importScripts(loader);\n";

/// The thresholds a proof reads its figures against. Each comes from the budget register
/// (`ambre-spec-budgets.md`) or from the roadmap row of the proof, never from this file alone.
pub mod threshold {
    /// `Call chunk, one seal or one open in the transform`: under 5 ms at the 99th percentile.
    pub const CHUNK_P99_MS: f64 = 5.0;
    /// `Call worker load`: under a quarter of one core.
    pub const WORKER_SHARE: f64 = 0.25;
    /// `Call video paint`: under 4 ms of UI thread per paint, at the 95th percentile.
    pub const PAINT_P95_MS: f64 = 4.0;
    /// `Call client proofs on Android`: nine videos reach the canvas at 30 fps.
    pub const CANVAS_FPS: f64 = 30.0;
    /// `Call client proofs on iOS`: the phone decodes the nine videos at 25 fps.
    pub const DECODE_FPS: f64 = 25.0;
    /// `Call videos forwarded to one receiver`: nine videos.
    pub const VIDEOS: usize = 9;
    /// The width of the top size of the call video row, 720p.
    pub const TOP_WIDTH: u64 = 1280;
    /// The width of the lowest size of the call video row, 180p.
    pub const LOW_WIDTH: u64 = 320;
}

/// The receiver a run measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receiver {
    /// A phone on the network, which a person drives.
    Phone,
    /// A Chrome with a window and its GPU on this machine, which the run drives.
    Desktop,
    /// A headless browser of the belt on this machine, which the run drives. The browser tier
    /// holds the proof host itself this way, and measures nothing.
    Headless,
}

/// What one run does, read from its variables.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub receiver: Receiver,
    /// The address of this machine the receiver reaches: the page and the media of the SFU.
    pub host: IpAddr,
    pub port: u16,
    /// The certificate and its key, in PEM, that a phone trusts for `host`.
    pub tls: Option<(PathBuf, PathBuf)>,
    pub senders: usize,
    /// The length of the paint phase, and of the worker phase.
    pub window: Duration,
    /// The length of the decode phase, none when zero.
    pub decode: Duration,
}

impl Plan {
    /// Reads the plan from `var`: `PROOF_RECEIVER`, `PROOF_HOST`, `PROOF_PORT`, `PROOF_CERT`,
    /// `PROOF_KEY`, `PROOF_SENDERS`, `PROOF_SECONDS` and `PROOF_DECODE_MINUTES`.
    ///
    /// # Errors
    ///
    /// The variable a phone needs and that is missing or malformed, by name.
    pub fn read(var: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let number = |name: &str, fallback: u64| -> Result<u64, String> {
            var(name).map_or(Ok(fallback), |v| {
                v.trim()
                    .parse()
                    .map_err(|_| format!("{name}: not a whole number: {v}"))
            })
        };
        let receiver = match var("PROOF_RECEIVER").as_deref() {
            None | Some("phone") => Receiver::Phone,
            Some("desktop") => Receiver::Desktop,
            Some("headless") => Receiver::Headless,
            Some(other) => {
                return Err(format!(
                    "PROOF_RECEIVER: phone, desktop or headless, not {other}"
                ));
            }
        };
        let host = match (receiver, var("PROOF_HOST")) {
            (_, Some(host)) => host
                .trim()
                .parse()
                .map_err(|_| format!("PROOF_HOST: not an IP address: {host}"))?,
            (Receiver::Desktop | Receiver::Headless, None) => std::net::Ipv4Addr::LOCALHOST.into(),
            (Receiver::Phone, None) => {
                return Err(
                    "PROOF_HOST: the address of this machine on the network of the phone".into(),
                );
            }
        };
        let tls = match (var("PROOF_CERT"), var("PROOF_KEY")) {
            (Some(cert), Some(key)) => Some((PathBuf::from(cert), PathBuf::from(key))),
            (None, None) if receiver != Receiver::Phone => None,
            _ => {
                return Err(
                    "PROOF_CERT and PROOF_KEY: the certificate of PROOF_HOST and its key, in PEM"
                        .into(),
                );
            }
        };
        let fallback_port = if tls.is_some() { 8443 } else { 0 };
        Ok(Self {
            receiver,
            host,
            port: u16::try_from(number("PROOF_PORT", fallback_port)?)
                .map_err(|_| "PROOF_PORT: past 65535".to_owned())?,
            tls,
            senders: usize::try_from(number("PROOF_SENDERS", 9)?)
                .map_err(|_| "PROOF_SENDERS: too large".to_owned())?
                .max(1),
            window: Duration::from_secs(number("PROOF_SECONDS", 60)?.max(10)),
            decode: Duration::from_secs(number("PROOF_DECODE_MINUTES", 0)? * 60),
        })
    }

    /// The scheme of the page: a phone needs a secure context, the loopback is one already.
    fn scheme(&self) -> &'static str {
        if self.tls.is_some() { "https" } else { "http" }
    }

    /// How many videos the receiver decodes: one per sender, nine at most.
    pub fn videos(&self) -> usize {
        self.senders.min(threshold::VIDEOS)
    }
}

/// What the host keeps of one run: the reports of the probe, and whether it asks for seals.
#[derive(Default)]
pub struct Host {
    reports: Mutex<Vec<Value>>,
    seal: AtomicBool,
    /// The person a phone signs in as at `/proof/sign-in`, through the
    /// provider of the belt (`PROOF-020`).
    phone: Mutex<Option<(crate::provider::Provider, String)>>,
}

impl Host {
    /// Lets a phone sign in as `person` through `provider`, at
    /// `/proof/sign-in`.
    pub fn sign_in_phone(&self, provider: crate::provider::Provider, person: String) {
        if let Ok(mut phone) = self.phone.lock() {
            *phone = Some((provider, person));
        }
    }

    /// The reports so far.
    pub fn reports(&self) -> Vec<Value> {
        self.reports.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// How many reports so far.
    pub fn len(&self) -> usize {
        self.reports.lock().map(|r| r.len()).unwrap_or(0)
    }

    /// Asks the probe to seal, or to stop.
    pub fn sealing(&self, on: bool) {
        self.seal.store(on, Ordering::SeqCst);
    }
}

/// The identifier of the seal requests of the probe: far above any the page issues.
const SEAL_ID: u64 = 1 << 52;

/// The command that seals 64 KiB under a passphrase, as the Logic thread posts it to the Sync
/// worker. Then the first bytes of its two answers. The probe posts the command, and reads an
/// answer by its first bytes.
pub fn seal_messages() -> Value {
    use ambre_bus::{LogicEvent, Request, RestCommand, RestEvent, SyncCommand};
    let id: ambre_core::Seq<Request> =
        postcard::from_bytes(&postcard::to_allocvec(&SEAL_ID).expect("an id encodes"))
            .expect("an id decodes");
    let command = SyncCommand::Rest {
        id,
        cmd: RestCommand::SealDocFile {
            plaintext: ambre_core::Confidential::<ambre_core::Plaintext>::new(vec![0x5a; 65_536]),
            // A passphrase the strength floor admits, so the worker derives
            // and seals rather than refusing it (`DOCFILE-022`).
            passphrase: ambre_core::Confidential::<ambre_core::Passphrase>::new(
                "anchovy glider ruckus tadpole".to_owned(),
            ),
        },
    };
    let answer = |evt: RestEvent| {
        postcard::to_allocvec(&LogicEvent::Rest { id: Some(id), evt }).expect("an answer encodes")
    };
    let mut sealed = answer(RestEvent::DocFileSealed {
        data: ambre_core::Payload::new(Vec::new()),
    });
    // The empty data ends on its length, one byte of zero, which a real answer does not share.
    sealed.pop();
    json!({
        "command": postcard::to_allocvec(&command).expect("a command encodes"),
        "sealed": sealed,
        "failed": answer(RestEvent::DocFileSealFailed),
    })
}

/// A response with `body` of `media`, cross-origin isolated and never cached.
fn file(body: impl Into<Body>, media: &str) -> Response<Body> {
    let mut resp = Response::new(body.into());
    if let Ok(value) = HeaderValue::from_str(media) {
        resp.headers_mut().insert(header::CONTENT_TYPE, value);
    }
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    serve::isolate(&mut resp);
    resp
}

/// The page with the probe as the first script of its head.
pub fn inject(page: &str) -> String {
    let tag = "<script src=\"/proof/probe.js\"></script>";
    match page
        .find("<head")
        .and_then(|at| page[at..].find('>').map(|end| at + end + 1))
    {
        Some(at) => format!("{}{tag}{}", &page[..at], &page[at..]),
        None => format!("{tag}{page}"),
    }
}

/// Answers a built file under `root`, the page with its probe.
async fn built(root: PathBuf, uri: Uri) -> Response<Body> {
    let path = serve::resolve(&root, &uri);
    match tokio::fs::read(&path).await {
        Ok(bytes) if path.file_name().is_some_and(|n| n == "index.html") => file(
            inject(&String::from_utf8_lossy(&bytes)),
            serve::media_type(&path),
        ),
        Ok(bytes) => file(bytes, serve::media_type(&path)),
        Err(_) => {
            let mut resp = Response::new(Body::empty());
            *resp.status_mut() = StatusCode::NOT_FOUND;
            resp
        }
    }
}

/// The routes of the proof host: the build with its probe, the relay and the SFU behind it,
/// and the two endpoints of the probe.
fn router(root: PathBuf, relay: String, sfu: String, host: Arc<Host>) -> axum::Router {
    use axum::routing::{get, post};
    let peer = serve::page_address();
    let socket = |upstream: String, peer: String| {
        move |ws: WebSocketUpgrade, uri: Uri| {
            let (upstream, peer) = (upstream.clone(), peer.clone());
            let path = uri.path().to_owned();
            async move { ws.on_upgrade(move |page| serve::join_socket(page, upstream, peer, path)) }
        }
    };
    let sfu_socket = {
        let peer = peer.clone();
        move |ws: WebSocketUpgrade| {
            let (sfu, peer) = (sfu.clone(), peer.clone());
            async move { ws.on_upgrade(move |page| serve::join_socket(page, sfu, peer, "/call".into())) }
        }
    };
    let seal = seal_messages();
    let reported = Arc::clone(&host);
    let (phone_host, phone_relay) = (Arc::clone(&host), relay.clone());
    axum::Router::new()
        .route("/api/ws", get(socket(relay.clone(), peer.clone())))
        .route(
            "/api/calls/{call}/socket",
            get(socket(relay.clone(), peer.clone())),
        )
        .route("/sfu/call", get(sfu_socket))
        .route(
            "/proof/probe.js",
            get(|| async { file(PROBE, "text/javascript") }),
        )
        .route(
            "/proof/call-shim.js",
            get(|| async { file(SHIM, "text/javascript") }),
        )
        .route(
            "/ambre-proof-call-worker.js",
            get(|| async { file(WRAPPER, "text/javascript") }),
        )
        .route(
            "/proof/seal",
            get(move || {
                let seal = seal.clone();
                async move { file(seal.to_string(), "application/json") }
            }),
        )
        // The sign-in of a phone. The provider of the belt hands out a code
        // for the person of the run. The page stores the state of that
        // sign-in, then opens its return (`PROOF-020`).
        .route(
            "/proof/sign-in",
            get(move || {
                let (host, relay) = (Arc::clone(&phone_host), phone_relay.clone());
                async move {
                    let phone = host.phone.lock().ok().and_then(|p| p.clone());
                    let Some((provider, person)) = phone else {
                        let mut resp = Response::new(Body::from("no sign-in for a phone"));
                        *resp.status_mut() = StatusCode::NOT_FOUND;
                        return resp;
                    };
                    let (code, state) =
                        crate::provider::provider_return(&relay, &provider, &person).await;
                    file(crate::provider::return_page(&code, &state), "text/html")
                }
            }),
        )
        .route(
            "/proof/report",
            post(move |body: axum::body::Bytes| {
                let host = Arc::clone(&reported);
                async move {
                    if let Ok(report) = serde_json::from_slice::<Value>(&body)
                        && let Ok(mut reports) = host.reports.lock()
                    {
                        reports.push(report);
                    }
                    let seal = host.seal.load(Ordering::SeqCst);
                    file(json!({ "seal": seal }).to_string(), "application/json")
                }
            }),
        )
        .fallback(move |req: Request<Body>| {
            let (root, relay, peer) = (root.clone(), relay.clone(), peer.clone());
            async move {
                if req.uri().path().starts_with("/api/") {
                    serve::forward(relay, peer, req).await
                } else {
                    built(root, req.uri().clone()).await
                }
            }
        })
}

/// A TLS listener for `axum::serve`: each handshake runs on a task of its own, so a client
/// that stalls in one holds no other.
struct TlsListener {
    accepted: tokio::sync::mpsc::Receiver<(
        tokio_rustls::server::TlsStream<tokio::net::TcpStream>,
        SocketAddr,
    )>,
    local: SocketAddr,
}

impl axum::serve::Listener for TlsListener {
    type Io = tokio_rustls::server::TlsStream<tokio::net::TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.accepted.recv().await {
            Some(accepted) => accepted,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        Ok(self.local)
    }
}

/// Wraps `listener` in TLS under the certificate `cert` and its key `key`, both in PEM.
fn tls(listener: tokio::net::TcpListener, cert: &Path, key: &Path) -> TlsListener {
    use tokio_rustls::rustls;
    use tokio_rustls::rustls::pki_types::pem::PemObject;
    use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(cert)
        .unwrap_or_else(|e| panic!("PROOF_CERT {}: {e}", cert.display()))
        .collect::<Result<_, _>>()
        .unwrap_or_else(|e| panic!("PROOF_CERT {}: {e}", cert.display()));
    let key = PrivateKeyDer::from_pem_file(key)
        .unwrap_or_else(|e| panic!("PROOF_KEY {}: {e}", key.display()));
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("the protocol versions of rustls")
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .expect("PROOF_CERT and PROOF_KEY: a certificate and its own key");
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let local = listener.local_addr().expect("the address of the host");
    let (tx, accepted) = tokio::sync::mpsc::channel(64);
    tokio::spawn(async move {
        loop {
            let Ok((tcp, addr)) = listener.accept().await else {
                continue;
            };
            let (acceptor, tx) = (acceptor.clone(), tx.clone());
            tokio::spawn(async move {
                let shake = tokio::time::timeout(Duration::from_secs(10), acceptor.accept(tcp));
                if let Ok(Ok(stream)) = shake.await {
                    let _ = tx.send((stream, addr)).await;
                }
            });
        }
    });
    TlsListener { accepted, local }
}

/// A host that is bound and not yet serving. The relay needs its address before it starts,
/// and the host needs the relay's before it serves.
pub struct Bound {
    listener: tokio::net::TcpListener,
    pub origin: String,
}

impl Bound {
    /// Binds the port of `plan` on its address, or on every address for a phone.
    pub async fn bind(plan: &Plan) -> Self {
        let on: IpAddr = match plan.receiver {
            Receiver::Phone => std::net::Ipv4Addr::UNSPECIFIED.into(),
            Receiver::Desktop | Receiver::Headless => plan.host,
        };
        let listener = tokio::net::TcpListener::bind((on, plan.port))
            .await
            .unwrap_or_else(|e| panic!("bind the proof host on port {}: {e}", plan.port));
        let port = listener.local_addr().expect("the host's address").port();
        let origin = format!(
            "{}://{}",
            plan.scheme(),
            SocketAddr::from((plan.host, port))
        );
        Self { listener, origin }
    }

    /// The address a page opens the signalling of the SFU at, behind this host.
    pub fn sfu_url(&self) -> String {
        format!(
            "{}/sfu/call",
            self.origin
                .replacen("https://", "wss://", 1)
                .replacen("http://", "ws://", 1)
        )
    }

    /// Serves the build in `root` until the run ends. `relay` and `sfu` are the HTTP base of
    /// the relay and of the signalling of the SFU.
    pub fn serve(self, plan: &Plan, root: PathBuf, relay: String, sfu: String, host: Arc<Host>) {
        assert!(
            root.join("index.html").is_file(),
            "no build in {}: run `trunk build`, or name an absolute BELT_DIST",
            root.display()
        );
        let app = router(root, relay, sfu, host);
        match &plan.tls {
            Some((cert, key)) => {
                let listener = tls(self.listener, cert, key);
                tokio::spawn(async move { axum::serve(listener, app).await });
            }
            None => {
                let listener = self.listener;
                tokio::spawn(async move { axum::serve(listener, app).await });
            }
        }
    }
}

#[cfg(test)]
mod run;

/// The unit tests of this module.
#[cfg(test)]
#[path = "proof_tests.rs"]
mod tests;
