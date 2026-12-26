//! Blind Relay server for Ambre.

// A length, count, sequence or timestamp here comes from a client or the
// store, so an overflow, a wrap or an arithmetic panic is refused. A test
// asserts by panicking, so the lint stops at its boundary, as the panic lints
// of `clippy.toml` do (`ARCH-028`).
#![cfg_attr(not(test), deny(clippy::arithmetic_side_effects))]

mod account;
mod auth;
mod compaction;
mod db;
mod deletion;
mod error;
mod extract;
mod hot_tail;
mod jwt;
mod metrics;
mod middleware;
mod oidc;
mod operator;
mod payload;
mod push;
mod redis_keys;
mod redis_ops;
mod retention;
mod routes;
mod s3;
mod secrets;
mod sessions;
mod state;
mod storage_cap;
mod supervise;
mod trash;
mod ws;

// Test-only: the crate is a binary, so no build outside the tests can call these.
#[cfg(test)]
mod log_guard;
#[cfg(test)]
mod test_helpers;

use axum::Router;
use axum::http::HeaderValue;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use ambre_core::{Sec, TimeSpan};
use state::{AppState, Config};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let command = operator::Command::of(std::env::args().skip(1))?;
    let dev_mode = std::env::var("DEV_MODE")
        .map(|v| matches!(v.as_str(), "1" | "true" | "TRUE"))
        .unwrap_or(false);
    let dev = if dev_mode {
        state::DevMode::On
    } else {
        state::DevMode::Off
    };
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| default_log_filter(dev)),
        )
        .init();
    supervise::install_panic_hook();

    if dev_mode {
        tracing::warn!("DEV_MODE enabled: POST /api/auth/dev/login is active (insecure, dev only)");
    }

    // The database password and the object store key of the local stack,
    // `docker-compose.yml` and `scripts/garage_init.py`, guard nothing. So the
    // relay falls back to them in development mode alone, and a deployment
    // that forgets one stops before it connects (`SRV-256`).
    let stack_var = |name: &str, local: &str| match std::env::var(name) {
        Ok(value) => Ok(value),
        Err(std::env::VarError::NotPresent) if dev_mode => {
            tracing::warn!(
                "{name} unset: the relay uses the value of the local stack (insecure, dev only)"
            );
            Ok(local.to_owned())
        }
        Err(std::env::VarError::NotPresent) => Err(format!("{name} must be set outside DEV_MODE")),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!("{name} is not valid Unicode")),
    };
    let database_url = stack_var(
        "DATABASE_URL",
        "postgres://ambre:ambre@localhost:5432/ambre_dev",
    )?;
    // Credentials come from the environment, with or without an endpoint
    // override: an empty key signs no request any store accepts.
    let access_key = stack_var("AWS_ACCESS_KEY_ID", "GK1c7374dda8bf9b67e1ed2022")?;
    let secret_key = stack_var(
        "AWS_SECRET_ACCESS_KEY",
        "b64c22af0c1f051c482b80d9cbde6751304fd0d084a565d2a5fb0342021899ca",
    )?;
    let redis_url = std::env::var("REDIS_URL").unwrap_or_else(|_| "redis://localhost:6379".into());
    let s3_endpoint = std::env::var("S3_ENDPOINT")
        .ok()
        .or_else(|| std::env::var("AWS_ENDPOINT_URL").ok());
    let s3_bucket = s3::StoreText::<s3::BucketName>::new(
        std::env::var("S3_BUCKET").unwrap_or_else(|_| "ambre-dev".into()),
    );
    let s3_env_prefix = s3::StoreText::<s3::EnvPrefix>::new(
        std::env::var("S3_ENV_PREFIX").unwrap_or_else(|_| "dev-ambre".into()),
    );
    let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());

    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(20)
        .connect(&database_url)
        .await?;

    sqlx::migrate!("./migrations").run(&db).await?;

    // rustis accepts a &str URL via IntoConfig trait
    let redis = rustis::client::Client::connect(redis_url.as_str())
        .await
        .map_err(|e| format!("failed to connect to Redis: {e}"))?;
    let store_version = redis_ops::require_store_version(&redis)
        .await
        .map_err(|e| format!("refusing to start: {e}"))?;
    tracing::info!(
        "Redis {}.{} meets the minimum",
        store_version.major,
        store_version.minor
    );

    // `Config::builder()` alone carries no region or credentials, so the SDK
    // falls back to the default chain (ending at the EC2 metadata endpoint).
    // That chain is unreachable off-EC2, and surfaces as a "dispatch failure" on
    // every request. Set both explicitly, the credentials read above.
    let aws_region = std::env::var("AWS_REGION").unwrap_or_else(|_| "us-east-1".to_owned());
    let mut s3_config =
        aws_sdk_s3::Config::builder().region(aws_sdk_s3::config::Region::new(aws_region));
    s3_config = s3_config.credentials_provider(aws_sdk_s3::config::Credentials::new(
        access_key,
        secret_key,
        None,
        None,
        "ambre-env",
    ));
    if let Some(endpoint) = s3_endpoint {
        s3_config = s3_config.endpoint_url(&endpoint).force_path_style(true);
    }
    let s3 = aws_sdk_s3::Client::from_conf(s3_config.build());

    // An empty client id means the provider is off (`SRV-074`). A redirect
    // or an issuer that is no URL stops the start, as a provider that does
    // not answer does.
    let mut oidc_registrations = Vec::new();
    for provider in ambre_core::OidcProvider::ALL {
        if let Some(registration) = oidc_registration(provider)? {
            oidc_registrations.push(registration);
        }
    }
    // Access-token signing key. In a multi-instance deployment the seed MUST be
    // shared, so any instance can verify a token minted by another. Absent
    // (dev), generate an ephemeral one so a restart simply forces clients to
    // refresh.
    // The hex text is the seed too, so `from_env` wipes it once read.
    let jwt_seed = match jwt::JwtSeed::from_env()? {
        Some(seed) => seed,
        None if dev_mode => {
            tracing::warn!(
                "JWT_SIGNING_SEED not set: generating an ephemeral signing key (tokens \
                 do not survive a restart, and multi-instance verification will fail)"
            );
            jwt::JwtSeed::generate().map_err(|e| format!("no CSPRNG for the JWT seed: {e}"))?
        }
        None => {
            // Outside DEV_MODE an ephemeral key is a misconfiguration: it breaks
            // multi-instance token verification and silently logs everyone out on
            // restart. Fail fast so the operator sets a shared seed.
            return Err("JWT_SIGNING_SEED must be set (64 hex chars) outside DEV_MODE".into());
        }
    };
    // The admission key of a call is never the access-token key. So either one rotates
    // alone, and the SFU verifies no session (`ambre-spec-call-media.md`).
    let admission_seed = match jwt::JwtSeed::admission_from_env()
        .map_err(|_| "CALL_ADMISSION_SEED must be 32 bytes in hex (64 hex chars)")?
    {
        Some(seed) => seed,
        None if dev_mode => {
            tracing::warn!("CALL_ADMISSION_SEED not set: generating an ephemeral admission key");
            jwt::JwtSeed::generate()
                .map_err(|e| format!("no CSPRNG for the admission seed: {e}"))?
        }
        None => {
            return Err("CALL_ADMISSION_SEED must be set (64 hex chars) outside DEV_MODE".into());
        }
    };
    // The link key signs the receipt of each thread link, and the client
    // holds its public half in its slot (`SRV-363`, `ZK-058`). A development
    // relay signs under the public dev seed, which only a development client
    // takes.
    let link_seed = match jwt::JwtSeed::link_from_env()
        .map_err(|_| "THREAD_LINK_SEED must be 32 bytes in hex (64 hex chars)")?
    {
        Some(seed) => seed,
        None if dev_mode => {
            tracing::warn!("THREAD_LINK_SEED not set: signing thread links under the dev seed");
            jwt::JwtSeed::dev_link()
        }
        None => {
            return Err("THREAD_LINK_SEED must be set (64 hex chars) outside DEV_MODE".into());
        }
    };
    let jwt_keys = std::sync::Arc::new(
        jwt::JwtKeys::from_seed(&jwt_seed)
            .with_admission(&admission_seed)
            .with_link(&link_seed),
    );
    drop(jwt_seed);
    drop(admission_seed);
    drop(link_seed);
    // The deployment names the link key its client pins, and a seed of
    // another key fails the start (`SRV-364`). The public half is logged, as
    // the admission key is, for a client build to pin.
    jwt_keys.holds_link_key(jwt::named_link_key()?)?;
    if let Some(key) = jwt_keys.link_key() {
        tracing::info!("THREAD_LINK_KEY={}", key.to_hex());
    }
    // The public key alone: the SFU verifies the admissions of a call with it.
    if let Some(key) = jwt_keys.admission_key() {
        tracing::info!("SFU_ADMISSION_KEY={}", key.to_hex());
    }

    let env_ttl = |name: &str, default: u64| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };

    // Only trust `X-Forwarded-For` when explicitly opted in, with the number
    // of proxies in front of the relay. Otherwise a client could forge the
    // header to rotate its rate-limit bucket and defeat brute-force limits.
    let trust_proxy_headers =
        state::ProxyTrust::from_setting(std::env::var("TRUST_PROXY_HEADERS").ok().as_deref());

    // The store answers whether it verifies the digest a link signs. Set here
    // and never through the default, which serves tests alone (`SRV-315`).
    let snapshot_custody = s3::read_snapshot_custody(&s3, &s3_bucket, &s3_env_prefix).await;

    let config = Config {
        s3_env_prefix,
        snapshot_custody,
        oidc_registrations,
        dev_mode: dev,
        compaction: compaction::Cadence::of(
            dev,
            std::env::var("DEV_COMPACT_AFTER")
                .ok()
                .and_then(|text| text.parse().ok()),
        ),
        trust_proxy_headers,
        access_ttl: TimeSpan::<Sec>::new(env_ttl("ACCESS_TTL_SECS", 900)),
        refresh_ttl: TimeSpan::<Sec>::new(env_ttl("REFRESH_TTL_SECS", 30 * 24 * 3600)),
        media_max_size: ambre_core::Count::<ambre_core::Octets>::new(env_ttl(
            "MEDIA_MAX_BYTES",
            100 * 1024 * 1024,
        )),
        snapshot_max_size: ambre_core::Count::<ambre_core::Octets>::new(env_ttl(
            "SNAPSHOT_MAX_BYTES",
            50 * 1024 * 1024,
        )),
        delta_max_size: ambre_core::Count::<ambre_core::Octets>::new(env_ttl(
            "DELTA_MAX_BYTES",
            4 * 1024 * 1024,
        )),
        ws_msg_rate_per_sec: state::limit_from_env::<state::RatePerSec>(env_ttl(
            "WS_MSG_RATE_PER_SEC",
            u64::from(ambre_core::Bounded::<state::RatePerSec>::default().get()),
        ))
        .map_err(|e| format!("WS_MSG_RATE_PER_SEC: {e}"))?,
        ws_msg_burst: state::limit_from_env::<state::Burst>(env_ttl(
            "WS_MSG_BURST",
            u64::from(ambre_core::Bounded::<state::Burst>::default().get()),
        ))
        .map_err(|e| format!("WS_MSG_BURST: {e}"))?,
        ephemeral_max_size: ambre_core::Count::<ambre_core::Octets>::new(env_ttl(
            "EPHEMERAL_MAX_BYTES",
            64 * 1024,
        )),
        // A cap the operator mistyped stops the start: it is never silently
        // off (`SRV-385`).
        storage_cap: storage_cap::StorageCap::from_setting(
            std::env::var("STORAGE_CAP_BYTES").ok().as_deref(),
        )?,
        // A retention the operator mistyped stops the start: it never keeps
        // nothing, or everything, by mistake (`SRV-389`).
        retention: retention::Retention::from_setting(
            std::env::var("DOCUMENT_RETENTION_DAYS").ok().as_deref(),
        )?,
        call_sfu: std::env::var("CALL_SFU_URL")
            .ok()
            .map(|url| ambre_core::Validated::parse(url.trim()))
            .transpose()
            .map_err(|e| format!("CALL_SFU_URL: {e}"))?,
        // A base that does not parse stops the start: every link would then
        // lead nowhere (`SRV-265`).
        s3_public_endpoint: match std::env::var("S3_PUBLIC_ENDPOINT") {
            Ok(base) => Some(
                base.trim()
                    .parse::<axum::http::Uri>()
                    .map_err(|e| format!("S3_PUBLIC_ENDPOINT: {e}"))
                    .and_then(|uri| {
                        s3::PublicEndpoint::new(uri).map_err(|e| format!("S3_PUBLIC_ENDPOINT: {e}"))
                    })?,
            ),
            Err(std::env::VarError::NotPresent) => None,
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err("S3_PUBLIC_ENDPOINT is not valid Unicode".into());
            }
        },
        ..Default::default()
    };

    // The register dates the retention of this start, so a retention set or
    // shortened on a running instance waits out its warning window (`SRV-388`).
    retention::record(&db, config.retention).await?;

    // OIDC is optional (a self-host / dev deployment may run without provider
    // login). But when credentials ARE configured, a discovery failure is a
    // misconfiguration we must not silently swallow into "login disabled". Log
    // at ERROR and fail-fast, so the operator notices at startup (M7).
    let oidc_clients = match oidc::start_oidc_clients(
        &config.oidc_registrations,
        oidc::ProviderTransport::of(config.dev_mode),
    )
    .await
    {
        Ok(clients) => clients,
        Err(e) => {
            tracing::error!("OIDC discovery failed with configured credentials: {e}");
            return Err(format!("OIDC initialization failed: {e}").into());
        }
    };
    if oidc_clients.is_empty() {
        tracing::warn!("OIDC not configured (provider login disabled)");
    }

    // Push wakes a device with every tab closed. It needs a VAPID key and a
    // contact; a relay without them answers that push is off (`PUSH-006`).
    let (push_state, push_queue) = start_push(dev)?;

    // One process-wide PubSub subscriber on the shared RESP3 connection, fanned
    // out in-process to interested WS connections. Cloned into every AppState.
    let pubsub = ws::PubSubHub::spawn(redis.clone());

    let state = Arc::new(AppState {
        db,
        redis: redis.clone(),
        pubsub: pubsub.clone(),
        s3,
        s3_bucket,
        config: Arc::new(config.clone()),
        jwt: jwt_keys.clone(),
        oidc_clients: oidc_clients.clone(),
        push: push_state.clone(),
    });
    // A command of the operator runs instead of the relay (`SRV-486`).
    if let Some(command) = command {
        println!("{}", operator::run(&state, command).await?);
        return Ok(());
    }
    if let Some(queue) = push_queue {
        tokio::spawn(push::send::run(Arc::clone(&state), queue));
    }

    // Under a cap, the blobs no write sized are measured once, beside the
    // requests: the count reads them as zero until then (`SRV-390`, `SRV-391`).
    tokio::spawn(storage_cap::measure_unsized(Arc::clone(&state)));

    // Spawn S3 flusher
    let flush_state = AppState {
        db: state.db.clone(),
        redis: redis.clone(),
        pubsub: pubsub.clone(),
        s3: state.s3.clone(),
        s3_bucket: state.s3_bucket.clone(),
        config: Arc::new(config.clone()),
        jwt: jwt_keys.clone(),
        oidc_clients: oidc_clients.clone(),
        push: push_state.clone(),
    };
    tokio::spawn(s3::global_s3_flusher(flush_state));

    // The compaction pass, at the period of `compaction::PASS_PERIOD`.
    let compact_state = AppState {
        db: state.db.clone(),
        redis: redis.clone(),
        pubsub: pubsub.clone(),
        s3: state.s3.clone(),
        s3_bucket: state.s3_bucket.clone(),
        config: Arc::new(config),
        jwt: jwt_keys.clone(),
        oidc_clients: oidc_clients.clone(),
        push: push_state.clone(),
    };
    tokio::spawn(snapshot_compaction_task(compact_state));

    // Config-driven, default-deny CORS (M17). `CORS_ALLOWED_ORIGINS` is a
    // comma-separated allow-list of the self-hoster's origins. A wildcard
    // (`allow_origin(Any)`) is only reachable behind `DEV_MODE`, so a production
    // deployment cannot accidentally ship an open origin.
    let cors = build_cors(
        &std::env::var("CORS_ALLOWED_ORIGINS").unwrap_or_default(),
        dev,
    );

    let app = public_router(state, cors);

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!(
        port = listener.local_addr()?.port(),
        "Ambre Blind Relay listening"
    );

    // The metrics take a listener of their own, which the public router never
    // serves (`SRV-257`). The loopback is the default, so no metric leaves the
    // host unless the operator names another address. Another address needs a
    // scrape token, or the relay refuses to start (`SRV-318`).
    let metrics_address = metrics::address()?;
    let scrape = ambre_metrics::ScrapeAccess::for_listener(
        metrics_address,
        secrets::scrape::scrape_token(),
    )?;
    let metrics_listener = tokio::net::TcpListener::bind(metrics_address).await?;
    tracing::info!(
        port = metrics_listener.local_addr()?.port(),
        "metrics listening"
    );
    tokio::spawn(async move {
        if let Err(e) = metrics::serve(metrics_listener, scrape).await {
            tracing::error!(error = %e, "the metrics listener stopped");
        }
    });

    // `into_make_service_with_connect_info` is REQUIRED for the rate limiter to
    // see the peer socket address (`ConnectInfo<SocketAddr>`). Without it the
    // extension is absent and every unauthenticated client collapses into one
    // shared `ip:unknown` bucket.
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .await?;

    Ok(())
}

/// The router of the public listener: the API alone. It serves no metric,
/// which take a listener of their own (`SRV-257`).
fn public_router(state: Arc<AppState>, cors: CorsLayer) -> Router {
    layered(
        Router::new().nest("/api", routes::api_router(Arc::clone(&state))),
        cors,
    )
    .with_state(state)
}

/// The content policy of every answer of the relay (`SRV-261`). The relay serves
/// no document, so an answer opened as a page loads nothing and frames in no page.
const ANSWER_POLICY: HeaderValue =
    HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'");

/// The strict transport policy of every answer of the relay (`SRV-270`). Two
/// years, subdomains included: the relay is reachable over one transport only.
const TRANSPORT_POLICY: HeaderValue =
    HeaderValue::from_static("max-age=63072000; includeSubDomains");

/// Sets the headers every answer of the relay carries, whatever its listener
/// and its route (`SRV-261`, `SRV-270`).
async fn stamp(mut answer: axum::response::Response) -> axum::response::Response {
    let headers = answer.headers_mut();
    headers.insert(axum::http::header::CONTENT_SECURITY_POLICY, ANSWER_POLICY);
    headers.insert(
        axum::http::header::STRICT_TRANSPORT_SECURITY,
        TRANSPORT_POLICY,
    );
    answer
}

/// The layers every route of the relay answers through, outermost last.
fn layered<S>(routes: Router<S>, cors: CorsLayer) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    routes
        // A panicking handler answers the generic `500` and its connection
        // keeps serving (`SRV-101`).
        .layer(supervise::catch_panics())
        .layer(cors)
        // Outside the panic and CORS layers, so the generic `500` and a
        // preflight answer carry the headers too.
        .layer(axum::middleware::map_response(stamp))
        // Per-request access log (method, path, status, latency). The span
        // records only the URI *path*, never the query string, so a query a
        // caller adds stays out of the log (M15, `SRV-031`). The socket takes
        // its token in its first frame, never in its address. Enable with
        // `tower_http=debug`.
        .layer(TraceLayer::new_for_http().make_span_with(
            |req: &axum::http::Request<axum::body::Body>| {
                tracing::debug_span!(
                    "request",
                    method = %req.method(),
                    path = %req.uri().path(),
                )
            },
        ))
}

/// The log filter when `RUST_LOG` names none (`ZK-046`).
///
/// The debug level names the document, the user and the author key of each
/// step. That is the membership graph `ZK-030` keeps out of the logs. So a
/// relay outside `DEV_MODE` logs at info, and debug takes an explicit
/// `RUST_LOG`.
/// The registration of `provider`, read from the variables under its prefix,
/// `OIDC_GOOGLE` or `OIDC`: `_CLIENT_ID`, `_CLIENT_SECRET`,
/// `_REDIRECT_URI` and `_ISSUER`. `None` when
/// the client id is unset or empty. Unset or empty, the issuer of the `google`
/// provider is Google's own, and the `oidc` provider stops the start
/// (`SRV-322`, `SRV-340`).
fn oidc_registration(
    provider: ambre_core::OidcProvider,
) -> Result<Option<oidc::OidcRegistration>, Box<dyn std::error::Error>> {
    let prefix = match provider {
        ambre_core::OidcProvider::Google => "OIDC_GOOGLE",
        ambre_core::OidcProvider::Oidc => "OIDC",
    };
    let read = |name: &str| std::env::var(format!("{prefix}_{name}")).unwrap_or_default();
    let client_id = read("CLIENT_ID");
    if client_id.is_empty() {
        return Ok(None);
    }
    let redirect_uri = openidconnect::RedirectUrl::new(read("REDIRECT_URI")).map_err(|e| {
        format!("OIDC initialization failed: {provider}: invalid redirect URI: {e}")
    })?;
    let issuer = Some(read("ISSUER"))
        .filter(|text| !text.is_empty())
        .map(openidconnect::IssuerUrl::new)
        .transpose()
        .map_err(|e| format!("OIDC initialization failed: {provider}: invalid issuer: {e}"))?;
    let issuer = oidc::provider_issuer(provider, issuer)
        .map_err(|e| format!("OIDC initialization failed: {e}"))?;
    Ok(Some(oidc::OidcRegistration {
        provider,
        issuer,
        client_id: openidconnect::ClientId::new(client_id),
        client_secret: ambre_core::Confidential::<oidc::OidcSecret>::new(read("CLIENT_SECRET")),
        redirect_uri,
    }))
}

/// The push state of a relay, and the queue its worker serves when push is on.
type StartedPush = (
    push::PushState,
    Option<tokio::sync::mpsc::Receiver<push::FanOut>>,
);

/// The push state the environment names (`PUSH-006`): on with
/// `VAPID_PRIVATE_KEY` and `VAPID_SUBJECT`, off without the key. A dev relay
/// draws a key, which a restart replaces, so its subscriptions lapse.
fn start_push(dev: state::DevMode) -> Result<StartedPush, Box<dyn std::error::Error>> {
    let key = match push::vapid::VapidKey::from_env()? {
        Some(key) => key,
        None if dev == state::DevMode::On => {
            tracing::warn!("VAPID_PRIVATE_KEY not set: drawing a push key a restart replaces");
            push::vapid::VapidKey::generate()
                .map_err(|e| format!("no CSPRNG for the push key: {e}"))?
        }
        None => {
            tracing::warn!("VAPID_PRIVATE_KEY not set: push notifications are off");
            return Ok((push::PushState::Off, None));
        }
    };
    // An empty line of a compose `.env` reads as unset.
    let subject = match std::env::var("VAPID_SUBJECT")
        .ok()
        .filter(|t| !t.is_empty())
    {
        Some(text) => push::vapid::VapidSubject::parse(&text)?,
        None if dev == state::DevMode::On => {
            push::vapid::VapidSubject::parse("mailto:dev@localhost")?
        }
        None => return Err("VAPID_SUBJECT must be set beside VAPID_PRIVATE_KEY".into()),
    };
    let services =
        push::endpoint::PushServices::from_setting(std::env::var("PUSH_SERVICES").ok().as_deref());
    let (pusher, queue) = push::Pusher::start(key, subject, services)?;
    Ok((push::PushState::On(Arc::new(pusher)), Some(queue)))
}

fn default_log_filter(dev_mode: state::DevMode) -> tracing_subscriber::EnvFilter {
    match dev_mode {
        state::DevMode::Off => {
            tracing_subscriber::EnvFilter::new("ambre_server=info,tower_http=info")
        }
        state::DevMode::On => {
            tracing_subscriber::EnvFilter::new("ambre_server=debug,tower_http=info")
        }
    }
}

/// Builds the CORS layer from a comma-separated allow-list, default-deny (M17).
///
/// - A non-empty, parseable allow-list -> exactly those origins are allowed.
/// - Empty list + `DEV_MODE` -> permissive `Any` (logged), for local dev only.
/// - Empty list + production -> no origins allowed (cross-origin denied).
///
/// `Any` is never reachable outside `DEV_MODE`, so a production deployment
/// cannot accidentally ship a wildcard origin.
fn build_cors(allowed: &str, dev_mode: state::DevMode) -> CorsLayer {
    let origins = parse_cors_origins(allowed);

    if !origins.is_empty() {
        return CorsLayer::new()
            .allow_origin(origins)
            .allow_methods(Any)
            .allow_headers(Any);
    }

    if dev_mode == state::DevMode::On {
        tracing::warn!("DEV_MODE: CORS allow_origin(Any) (insecure, dev only)");
        CorsLayer::new()
            .allow_origin(Any)
            .allow_methods(Any)
            .allow_headers(Any)
    } else {
        tracing::warn!("CORS_ALLOWED_ORIGINS not set: all cross-origin requests will be denied");
        CorsLayer::new()
    }
}

/// Parses a comma-separated CORS allow-list into valid origin header values,
/// dropping empty and unparseable entries. Split out from `build_cors` so the
/// parsing is unit-testable without constructing a `CorsLayer`.
fn parse_cors_origins(allowed: &str) -> Vec<HeaderValue> {
    allowed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|o| o.parse().ok())
        .collect()
}

/// Background task that periodically compacts old snapshots.
///
/// Runs once per Axum instance, one pass each `compaction::PASS_PERIOD`
/// (`SRV-277`). A pass queries for snapshots beyond
/// `compaction::SNAPSHOTS_KEPT` per document, and deletes them from S3 and
/// PostgreSQL. Snapshots with most recent `created_at` are kept. A pass that
/// panics is lost alone, and the next period runs the next one (`SRV-101`).
async fn snapshot_compaction_task(state: state::AppState) {
    compaction::every(state.config.compaction.period, || async {
        supervise::contained("snapshot compaction", compact_once(&state)).await;
    })
    .await;
}

/// One compaction pass: the old snapshots, the delta index they cover, then
/// the inline tails of idle documents.
async fn compact_once(state: &state::AppState) {
    // 1. Compact old snapshots: keep the most recent per document, delete
    //    the rest from S3 and Postgres.
    match db::find_compactable_snapshots(&state.db, compaction::SNAPSHOTS_KEPT).await {
        Ok(compactable) if !compactable.is_empty() => {
            tracing::info!(
                count = compactable.len(),
                "compaction: deleting old snapshots"
            );
            for snap in &compactable {
                // Delete S3 object (best-effort; orphaned objects are harmless).
                if let Err(e) = state
                    .s3
                    .delete_object()
                    .bucket(state.s3_bucket.as_str())
                    .key(&snap.s3_key)
                    .send()
                    .await
                {
                    tracing::warn!(
                        error = %e,
                        "compaction: S3 delete failed, removing DB row anyway"
                    );
                }

                if let Err(e) = db::delete_snapshot(&state.db, &snap.id).await {
                    tracing::error!(
                        error = %e,
                        "compaction: DB delete failed"
                    );
                }
            }
        }
        Ok(_) => tracing::debug!("compaction: no snapshots to delete"),
        Err(e) => tracing::error!("compaction query failed: {e:?}"),
    }

    // 2. Trim the delta index: drop `updates` every retained snapshot has
    //    already folded in (seq <= MIN(covered_seq) per document). Runs every
    //    cycle regardless of snapshot deletion -- a document can gain a
    //    covering snapshot without crossing the keep threshold. Without this
    //    the `updates` table grows unbounded (the dropped snapshot FK no
    //    longer cascades old deltas away).
    match hot_tail::trim(state).await {
        Ok(n) if n.is_zero() => {}
        Ok(n) => tracing::info!(purged = n.get(), "compaction: trimmed superseded updates"),
        Err(e) => tracing::error!("compaction: purge superseded updates failed: {e:?}"),
    }

    // 3. Move the inline tail of every idle document into a batch object.
    hot_tail::move_idle_tails(state).await;
}

#[cfg(test)]
mod cors_tests {
    use super::parse_cors_origins;

    #[test]
    fn parses_and_trims_multiple_origins() {
        let origins = parse_cors_origins(" https://a.example , https://b.example ");
        assert_eq!(origins.len(), 2);
        assert_eq!(origins[0], "https://a.example");
        assert_eq!(origins[1], "https://b.example");
    }

    #[test]
    fn empty_list_yields_no_origins() {
        assert!(parse_cors_origins("").is_empty());
        assert!(parse_cors_origins("   ").is_empty());
        assert!(parse_cors_origins(" , , ").is_empty());
    }
}

#[cfg(test)]
mod log_filter_tests {
    use super::default_log_filter;
    use crate::state::DevMode;
    use tracing_subscriber::filter::LevelFilter;

    #[test]
    fn the_default_filter_is_info_outside_dev_mode() {
        assert_eq!(
            default_log_filter(DevMode::Off).max_level_hint(),
            Some(LevelFilter::INFO)
        );
        assert_eq!(
            default_log_filter(DevMode::On).max_level_hint(),
            Some(LevelFilter::DEBUG)
        );
    }
}

#[cfg(test)]
mod answer_policy_tests {
    use super::{build_cors, layered};
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Method, Request, StatusCode, header};
    use axum::routing::get;
    use tower::ServiceExt;

    async fn boom() -> &'static str {
        panic!("forced by a test")
    }

    /// `SRV-261`, `SRV-270`: a success and the generic `500` of a panic carry
    /// the policy that loads nothing and the strict transport policy.
    #[tokio::test]
    async fn every_answer_carries_the_policy_that_loads_nothing() {
        let app: Router = layered(
            Router::new()
                .route("/ok", get(|| async { "fine" }))
                .route("/boom", get(boom)),
            build_cors("", crate::state::DevMode::Off),
        );
        for (path, status) in [
            ("/ok", StatusCode::OK),
            ("/boom", StatusCode::INTERNAL_SERVER_ERROR),
            ("/missing", StatusCode::NOT_FOUND),
        ] {
            let answer = app
                .clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(answer.status(), status, "{path}");
            assert_eq!(
                answer
                    .headers()
                    .get(header::CONTENT_SECURITY_POLICY)
                    .unwrap(),
                "default-src 'none'; frame-ancestors 'none'",
                "{path}"
            );
            assert_eq!(
                answer
                    .headers()
                    .get(header::STRICT_TRANSPORT_SECURITY)
                    .unwrap(),
                TRANSPORT,
                "{path}"
            );
        }
    }

    /// The strict transport policy of `SRV-270`, as a browser reads it.
    const TRANSPORT: &str = "max-age=63072000; includeSubDomains";

    /// Each route the public router declares, with each of its methods, read
    /// from the source of the router itself. A route added later is covered
    /// without an edit of the test.
    fn declared_routes() -> Vec<(Method, String)> {
        const SOURCE: &str = include_str!("routes/router.rs");
        let body = SOURCE
            .split("pub fn api_router(")
            .nth(1)
            .expect("the router function");
        body.split(".route(")
            .skip(1)
            .flat_map(|call| {
                let path = call.split('"').nth(1).expect("a path literal");
                let path = path
                    .split('/')
                    .map(|segment| {
                        if segment.starts_with('{') {
                            "00000000-0000-0000-0000-000000000000"
                        } else {
                            segment
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                [
                    ("get(", Method::GET),
                    ("post(", Method::POST),
                    ("put(", Method::PUT),
                    ("patch(", Method::PATCH),
                    ("delete(", Method::DELETE),
                ]
                .into_iter()
                .filter(move |(call_of, _)| call.contains(call_of))
                .map(move |(_, method)| (method, format!("/api{path}")))
            })
            .collect()
    }

    /// `SRV-270`: each route of the public listener answers with the strict
    /// transport policy, under each of its methods. An unknown route, a
    /// preflight and the scrape of the metrics listener answer with it too.
    /// A request carries no token, so most answers are refusals.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn every_route_answers_with_the_strict_transport_policy(pool: sqlx::PgPool) {
        let state = crate::test_helpers::test_app_state(pool).await;
        let public = crate::public_router(state, build_cors("", crate::state::DevMode::Off));
        let routes = declared_routes();
        assert!(
            routes.len() > 40 && routes.iter().any(|(_, path)| path == "/api/ws"),
            "the parse found {} routes",
            routes.len()
        );
        let mut requests: Vec<(axum::Router, Request<Body>)> = routes
            .into_iter()
            .map(|(method, path)| {
                let request = Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .unwrap();
                (public.clone(), request)
            })
            .collect();
        requests.push((
            public.clone(),
            Request::get("/api/no-such-route")
                .body(Body::empty())
                .unwrap(),
        ));
        requests.push((
            public.clone(),
            Request::builder()
                .method(Method::OPTIONS)
                .uri("/api/auth/me")
                .header(header::ORIGIN, "https://example.org")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(Body::empty())
                .unwrap(),
        ));
        requests.push((
            crate::metrics::router(ambre_metrics::ScrapeAccess::Loopback),
            Request::get(crate::metrics::ROUTE)
                .body(Body::empty())
                .unwrap(),
        ));
        // A scrape the token refuses carries the policy too (`SRV-318`).
        requests.push((
            crate::metrics::router(ambre_metrics::ScrapeAccess::Token(
                ambre_core::Credential::new("north-wind".to_owned()),
            )),
            Request::get(crate::metrics::ROUTE)
                .body(Body::empty())
                .unwrap(),
        ));
        for (app, request) in requests {
            let line = format!("{} {}", request.method(), request.uri());
            let answer = app.oneshot(request).await.unwrap();
            assert_eq!(
                answer
                    .headers()
                    .get(header::STRICT_TRANSPORT_SECURITY)
                    .map(|v| v.to_str().unwrap()),
                Some(TRANSPORT),
                "{line} answered {} without the policy",
                answer.status()
            );
        }
    }
}

#[cfg(test)]
mod isolation_tests {
    /// The development server's configuration, the one page server this
    /// repository ships.
    const TRUNK: &str = include_str!("../../../Trunk.toml");

    /// The header lines of `[serve.headers]`, which Trunk sets on every answer.
    fn served_headers() -> &'static str {
        TRUNK
            .split("[serve.headers]")
            .nth(1)
            .and_then(|rest| rest.split("\n[").next())
            .unwrap_or("")
    }

    /// `SRV-171`: the page that loads the client is served cross-origin
    /// isolated, both headers set on the development server.
    #[test]
    fn the_page_is_served_cross_origin_isolated() {
        let headers = served_headers();
        for line in [
            r#""Cross-Origin-Opener-Policy" = "same-origin""#,
            r#""Cross-Origin-Embedder-Policy" = "credentialless""#,
        ] {
            assert!(headers.lines().any(|l| l.trim() == line), "{line}");
        }
    }

    /// `SRV-281`: the development server answers every path with a content
    /// policy that refuses any frame, and with no other policy.
    #[test]
    fn the_development_server_refuses_a_frame() {
        let policies: Vec<&str> = served_headers()
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with(r#""Content-Security-Policy""#))
            .collect();
        assert_eq!(
            policies,
            [r#""Content-Security-Policy" = "frame-ancestors 'none'""#]
        );
    }
}
