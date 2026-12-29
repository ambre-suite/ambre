//! The relay, run as a deployment runs it: the `ambre-server` binary.
//!
//! The belt starts the binary on a free port in dev mode, so the page signs in
//! with a name and no provider. A relay started with the variables of the
//! belt's identity provider signs a page in through it (`crate::provider`). The page reaches it through the belt's own
//! server, which forwards `/api` there, as Trunk's proxy does in development.
//! The relay needs its three backing services (`just services-up`). It signs
//! its object store requests with the keys of the local store, never with the
//! shell's AWS keys: `BELT_S3_ACCESS_KEY` and `BELT_S3_SECRET_KEY` name others.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// One running relay process, killed when the test ends.
pub struct Relay {
    pub base: String,
    /// Who answers the exchange of a provider return for a page of this relay.
    pub exchange: Exchange,
    process: Mutex<Child>,
    /// The variables the test set, for a relay it starts again.
    env: Vec<(String, String)>,
    /// What the relay logs, kept for a relay whose cadence a test shrinks
    /// ([`Relay::compacting`]).
    log: Option<PathBuf>,
}

/// Who answers the exchange of a provider return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exchange {
    /// The belt's server stands in for it: the relay holds no provider
    /// (`crate::serve`).
    StandIn,
    /// The relay exchanges the code with the provider it was configured with.
    Relay,
}

/// The variable whose value configures the provider of the relay.
const PROVIDER_CLIENT: &str = "OIDC_GOOGLE_CLIENT_ID";

/// The relay binary: `BELT_RELAY`, or the debug build of the workspace.
fn binary() -> String {
    std::env::var("BELT_RELAY").unwrap_or_else(|_| {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/debug/ambre-server")
            .display()
            .to_string()
    })
}

/// The variable `name`, or `default` when it is unset.
fn belt_var(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

/// Runs the relay at `base` with the variables `env`, its log in `log`.
fn run(base: &str, env: &[(String, String)], log: Option<&Path>) -> Child {
    let written = log.map_or_else(Stdio::null, |log| {
        Stdio::from(std::fs::File::create(log).expect("the log of the relay"))
    });
    Command::new(binary())
        .env("BIND_ADDR", base.trim_start_matches("http://"))
        // Each relay of a parallel run scrapes on a port of its own.
        .env("METRICS_ADDR", "127.0.0.1:0")
        .env("DEV_MODE", "true")
        // The belt's server is the reverse proxy, and gives each page an
        // address of its own (`serve::page_address`).
        .env("TRUST_PROXY_HEADERS", "true")
        .env(
            "S3_ENDPOINT",
            std::env::var("S3_ENDPOINT").unwrap_or_else(|_| "http://localhost:9000".into()),
        )
        // The relay reads its object store keys from the AWS variables. An
        // AWS profile in the shell would sign the uploads with a key the
        // local store refuses, so the belt names the store's own keys. They
        // are the dev key of `scripts/garage_init.py`.
        .env(
            "AWS_ACCESS_KEY_ID",
            belt_var("BELT_S3_ACCESS_KEY", "GK1c7374dda8bf9b67e1ed2022"),
        )
        .env(
            "AWS_SECRET_ACCESS_KEY",
            belt_var(
                "BELT_S3_SECRET_KEY",
                "b64c22af0c1f051c482b80d9cbde6751304fd0d084a565d2a5fb0342021899ca",
            ),
        )
        .envs(env.iter().map(|(name, value)| (name, value)))
        .stdout(written)
        .stderr(if std::env::var_os("BELT_VERBOSE").is_some() {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()
        .expect("start the relay: run `cargo build -p ambre-server`, or set BELT_RELAY")
}

impl Relay {
    /// Starts the relay and waits until it answers.
    pub async fn start() -> Self {
        Self::start_with(&[]).await
    }

    /// As [`Relay::start`], with a snapshot asked each `deltas` deltas of a
    /// document, and a trim a second (`SRV-277`). A deployment waits for
    /// hundreds of deltas, so no test would reach a trim.
    pub async fn compacting(deltas: u64) -> Self {
        let env = [
            ("DEV_COMPACT_AFTER", deltas.to_string()),
            // The last target says each delta it stores.
            (
                "RUST_LOG",
                "ambre_server=info,ambre_server::ws::handler::message=debug".to_owned(),
            ),
        ];
        Self::start_logged(
            &env,
            Some(std::env::temp_dir().join(format!("ambre-relay-{}.log", uuid::Uuid::new_v4()))),
        )
        .await
    }

    /// How many passes of this relay dropped deltas so far.
    pub fn trims(&self) -> usize {
        self.said("trimmed superseded updates")
    }

    /// How many deltas reached this relay so far, in every document.
    pub fn deltas(&self) -> usize {
        self.said("insert_update doc=")
    }

    /// How many times the log of this relay says `words`.
    fn said(&self, words: &str) -> usize {
        self.log.as_ref().map_or(0, |log| {
            let log = std::fs::read_to_string(log).expect("the log of the relay");
            log.matches(words).count()
        })
    }

    /// As [`Relay::start`], with the variables `env` set: the admission key of a call and the
    /// address of its SFU, for a call test.
    pub async fn start_with(env: &[(&str, String)]) -> Self {
        Self::start_logged(env, None).await
    }

    async fn start_logged(env: &[(&str, String)], log: Option<PathBuf>) -> Self {
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .map(|a| a.port())
            .expect("a free local port");
        let base = format!("http://127.0.0.1:{port}");
        let exchange = if env.iter().any(|(name, _)| *name == PROVIDER_CLIENT) {
            Exchange::Relay
        } else {
            Exchange::StandIn
        };
        let env: Vec<_> = env
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();
        let process = Mutex::new(run(&base, &env, log.as_deref()));
        let relay = Self {
            base,
            exchange,
            process,
            env,
            log,
        };
        relay.wait_up().await;
        relay
    }

    /// Ends the relay as an update of the server does: each socket drops, and
    /// none opens until [`start_again`](Self::start_again).
    pub fn stop(&self) {
        let mut process = self.process();
        let _ = process.kill();
        let _ = process.wait();
    }

    /// Starts a stopped relay at the address it had, and waits until it answers.
    pub async fn start_again(&self) {
        *self.process() = run(&self.base, &self.env, self.log.as_deref());
        self.wait_up().await;
    }

    fn process(&self) -> std::sync::MutexGuard<'_, Child> {
        self.process.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits until the relay answers.
    async fn wait_up(&self) {
        let base = &self.base;
        let http = reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("an HTTP client");
        let probe = crate::serve::page_address();
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let up = http
                .get(format!("{base}/api/auth/config"))
                .header(crate::serve::FORWARDED_FOR, &probe)
                .send()
                .await;
            if up.is_ok_and(|r| r.status().is_success()) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "the relay did not answer: are postgres, redis and the object store up?"
            );
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
}

impl Relay {
    /// Stops the relay where it stands: it answers nothing until
    /// [`resume`](Self::resume), and drops no connection. It holds an open
    /// slow in every engine, where a paused worker needs Chrome.
    pub fn pause(&self) {
        self.signal("-STOP");
    }

    /// Lets a paused relay run again.
    pub fn resume(&self) {
        self.signal("-CONT");
    }

    fn signal(&self, name: &str) {
        let sent = Command::new("kill")
            .args([name, &self.process().id().to_string()])
            .status();
        assert!(sent.is_ok_and(|s| s.success()), "kill {name}");
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stop();
        if let Some(log) = &self.log {
            let _ = std::fs::remove_file(log);
        }
    }
}
