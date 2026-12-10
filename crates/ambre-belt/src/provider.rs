//! An identity provider the belt runs on the loopback (`PROOF-020`).
//!
//! A relay started with [`Provider::relay_env`] discovers it as its `google`
//! provider, through its normal configuration of an issuer (`SRV-322`). The
//! provider publishes its discovery document and its key. It hands out a code
//! for an authorization URL and a person, and answers that code with an
//! identity token it signs for the person. The code is good once, and only
//! under the verifier whose challenge the URL carried.
//!
//! A page never follows the provider's address: the client follows the
//! authorization host of Google alone (`CHROME-139`). The belt plays the
//! person and the provider instead. It asks the relay for the address, takes
//! the code here, and returns to the page as the provider would
//! ([`sign_in`]). From there the page runs the exchange of a release build.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use openidconnect::core::{
    CoreIdToken, CoreIdTokenClaims, CoreJwsSigningAlgorithm, CoreRsaPrivateSigningKey,
};
use openidconnect::{
    Audience, EmptyAdditionalClaims, EndUserEmail, EndUserName, IssuerUrl, JsonWebKeyId, Nonce,
    PkceCodeChallenge, PkceCodeVerifier, PrivateSigningKey, StandardClaims, SubjectIdentifier,
};
use rsa::pkcs1::EncodeRsaPrivateKey;
use serde_json::{Value, json};

use crate::page::Page;

/// The client the provider knows, and its secret.
pub const CLIENT_ID: &str = "belt-client";
const CLIENT_SECRET: &str = "belt-secret";

/// The domain of the address of each person. The invite helpers of the belt
/// name a person by an address on it (`crate::murmure`).
pub const EMAIL_DOMAIN: &str = "dev.local";

/// What one authorization left for the token endpoint to check.
struct Grant {
    person: String,
    challenge: String,
    nonce: String,
}

struct Shared {
    issuer: String,
    key: CoreRsaPrivateSigningKey,
    /// The open grants, by the code each one handed out.
    grants: HashMap<String, Grant>,
}

/// A running provider. Its address is its issuer.
#[derive(Clone)]
pub struct Provider {
    pub issuer: String,
    shared: Arc<Mutex<Shared>>,
}

/// A fresh RSA key under the key id `kid`: the provider signs with it.
fn signing_key(kid: &str) -> CoreRsaPrivateSigningKey {
    let key = rsa::RsaPrivateKey::new(&mut rsa::rand_core::OsRng, 2048).expect("an RSA key");
    let pem = key
        .to_pkcs1_pem(rsa::pkcs8::LineEnding::LF)
        .expect("the key in PEM");
    CoreRsaPrivateSigningKey::from_pem(&pem, Some(JsonWebKeyId::new(kid.into())))
        .expect("a signing key")
}

/// The value of the query parameter `name` of `url`.
fn param(url: &reqwest::Url, name: &str) -> String {
    url.query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| panic!("no {name} in the authorization URL {url}"))
}

impl Provider {
    /// Starts the provider on a free port of the loopback.
    pub async fn spawn() -> Self {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind the provider");
        let issuer = format!("http://{}", listener.local_addr().expect("its address"));
        let provider = Self {
            issuer: issuer.clone(),
            shared: Arc::new(Mutex::new(Shared {
                issuer: issuer.clone(),
                key: signing_key("belt"),
                grants: HashMap::new(),
            })),
        };
        let metadata = json!({
            "issuer": issuer,
            "authorization_endpoint": format!("{issuer}/authorize"),
            "token_endpoint": format!("{issuer}/token"),
            "jwks_uri": format!("{issuer}/jwks"),
            "response_types_supported": ["code"],
            "subject_types_supported": ["public"],
            "id_token_signing_alg_values_supported": ["RS256"],
        });
        let jwks = {
            let shared = provider.shared.lock().expect("the provider state");
            json!({ "keys": [shared.key.as_verification_key()] })
        };
        let shared = Arc::clone(&provider.shared);
        let app = axum::Router::new()
            .route(
                "/.well-known/openid-configuration",
                axum::routing::get(move || async move { axum::Json(metadata) }),
            )
            .route(
                "/jwks",
                axum::routing::get(move || async move { axum::Json(jwks) }),
            )
            .route(
                "/token",
                axum::routing::post(
                    move |axum::extract::Form(form): axum::extract::Form<
                        HashMap<String, String>,
                    >| async move { token(&shared, &form) },
                ),
            );
        tokio::spawn(async move { axum::serve(listener, app).await });
        provider
    }

    /// The variables that make a relay discover this provider as its `google`
    /// provider (`SRV-322`). The relay sends the redirect to the provider
    /// alone, which reads none: the belt returns to each page itself.
    pub fn relay_env(&self) -> [(&'static str, String); 4] {
        [
            ("OIDC_GOOGLE_CLIENT_ID", CLIENT_ID.to_owned()),
            ("OIDC_GOOGLE_CLIENT_SECRET", CLIENT_SECRET.to_owned()),
            ("OIDC_GOOGLE_ISSUER", self.issuer.clone()),
            (
                "OIDC_GOOGLE_REDIRECT_URI",
                "http://localhost/signin/google".to_owned(),
            ),
        ]
    }

    /// What the provider does once `person` signs in at `url`, the
    /// authorization URL the relay made. It keeps the challenge and the
    /// one-time value the URL carries, and returns the code it hands back.
    pub fn authorize(&self, url: &str, person: &str) -> String {
        let url = reqwest::Url::parse(url).expect("an authorization URL");
        assert_eq!(param(&url, "client_id"), CLIENT_ID, "another client");
        let code = format!("code-{}", uuid::Uuid::new_v4().simple());
        self.shared
            .lock()
            .expect("the provider state")
            .grants
            .insert(
                code.clone(),
                Grant {
                    person: person.to_owned(),
                    challenge: param(&url, "code_challenge"),
                    nonce: param(&url, "nonce"),
                },
            );
        code
    }
}

/// The token endpoint. The code it handed out, under the verifier whose
/// challenge the authorization carried, answers with an identity token signed
/// for the person of that code. Anything else is refused. A code is good once.
fn token(shared: &Mutex<Shared>, form: &HashMap<String, String>) -> axum::response::Response {
    use axum::response::IntoResponse;
    let mut shared = shared.lock().expect("the provider state");
    let Some(grant) = form.get("code").and_then(|code| shared.grants.remove(code)) else {
        return refused();
    };
    let verifier = PkceCodeVerifier::new(form.get("code_verifier").cloned().unwrap_or_default());
    if PkceCodeChallenge::from_code_verifier_sha256(&verifier).as_str() != grant.challenge {
        return refused();
    }
    let now = chrono::Utc::now();
    let claims = CoreIdTokenClaims::new(
        IssuerUrl::new(shared.issuer.clone()).expect("the issuer"),
        vec![Audience::new(CLIENT_ID.into())],
        now + chrono::Duration::minutes(5),
        now,
        StandardClaims::new(SubjectIdentifier::new(format!("belt-{}", grant.person)))
            .set_email(Some(EndUserEmail::new(format!(
                "{}@{EMAIL_DOMAIN}",
                grant.person
            ))))
            .set_email_verified(Some(true))
            .set_name(Some(EndUserName::new(grant.person.clone()).into())),
        EmptyAdditionalClaims {},
    )
    .set_nonce(Some(Nonce::new(grant.nonce)));
    let id_token = CoreIdToken::new(
        claims,
        &shared.key,
        CoreJwsSigningAlgorithm::RsaSsaPkcs1V15Sha256,
        None,
        None,
    )
    .expect("a signed identity token");
    axum::Json(json!({
        "access_token": "belt-access",
        "token_type": "bearer",
        "id_token": id_token.to_string(),
    }))
    .into_response()
}

fn refused() -> axum::response::Response {
    use axum::response::IntoResponse;
    (
        axum::http::StatusCode::BAD_REQUEST,
        axum::Json(json!({ "error": "invalid_grant" })),
    )
        .into_response()
}

/// The return of `provider` for `person`: the code it handed out and the
/// state of the sign-in the relay at `relay` started.
pub async fn provider_return(relay: &str, provider: &Provider, person: &str) -> (String, String) {
    let http = reqwest::Client::builder()
        .no_proxy()
        .build()
        .expect("an HTTP client");
    let answered = http
        .get(format!("{relay}/api/auth/google/login"))
        .header(crate::serve::FORWARDED_FOR, crate::serve::page_address())
        .send()
        .await
        .expect("the relay answers the sign-in")
        .error_for_status()
        .expect("the relay starts a provider sign-in: is it started with Provider::relay_env?")
        .bytes()
        .await
        .expect("the answer of the sign-in");
    let login: Value = serde_json::from_slice(&answered).expect("the sign-in as JSON");
    let url = login["url"].as_str().expect("the address of the provider");
    let state = login["state"].as_str().expect("the state").to_owned();
    (provider.authorize(url, person), state)
}

/// The address the provider sends the browser back to, on `origin`.
pub fn return_address(origin: &str, code: &str, state: &str) -> String {
    let mut back =
        reqwest::Url::parse("http://belt.invalid/signin/google").expect("the return address");
    back.query_pairs_mut()
        .append_pair("code", code)
        .append_pair("state", state);
    format!(
        "{origin}{}?{}",
        back.path(),
        back.query().unwrap_or_default()
    )
}

/// A page that does in a browser what [`sign_in`] does through WebDriver:
/// it stores the `state` of the sign-in, then opens the return of `code`.
/// The proof host serves it to a phone, which no WebDriver drives.
pub fn return_page(code: &str, state: &str) -> String {
    let state_js = Value::String(state.to_owned());
    let back = Value::String(return_address("", code, state));
    format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Sign in</title><script>\
         sessionStorage.setItem('ambre.signin.state', {state_js}); \
         location.replace({back});</script>"
    )
}

/// Signs `person` in on `page` through `provider`, as a release build signs
/// in, then sets up the keys the new account owes. Waits for the document
/// list under that person, and for the session the device keeps.
///
/// The page stores the state of the sign-in, as following the address would.
/// It then boots on the return, and its Sync worker has the relay exchange the
/// code with the provider. No name and no seed comes from the belt.
///
/// The worker keeps the session in a write of its own, which the list does
/// not wait for. A caller that loads another page at once would abort that
/// write, and the next page would boot signed out (`SRV-323`).
pub async fn sign_in(page: &Page, provider: &Provider, person: &str) {
    let (code, state) = provider_return(&page.relay().base, provider, person).await;
    page.browser
        .script(
            "sessionStorage.setItem('ambre.signin.state', arguments[0]); return true;",
            json!([state]),
        )
        .await;
    page.browser
        .goto(&return_address(&page.origin, &code, &state))
        .await;
    crate::account::set_up_keys(page).await;
    crate::account::follow(page, ".ambre-words-done").await;
    crate::account::wait_list(page, person).await;
    kept_record(page, person, true).await;
}

/// What the page reads of the record the Sync worker keeps, in the
/// IndexedDB of its origin. `needle` is a text the record must not hold
/// in the clear. The script never creates the database, so it never
/// races the worker's first open.
const KEPT_RECORD: &str = "const done = arguments[arguments.length - 1]; \
    const needle = arguments[0]; \
    (async () => { \
      const dbs = await indexedDB.databases(); \
      if (!dbs.some((d) => d.name === 'ambre-session')) return { present: false }; \
      const db = await new Promise((ok, ko) => { \
        const r = indexedDB.open('ambre-session'); r.onsuccess = () => ok(r.result); \
        r.onerror = () => ko(r.error); }); \
      if (!db.objectStoreNames.contains('session')) { db.close(); return { present: false }; } \
      const r = await new Promise((ok, ko) => { \
        const g = db.transaction('session').objectStore('session').get('kept'); \
        g.onsuccess = () => ok(g.result); g.onerror = () => ko(g.error); }); \
      db.close(); \
      if (!r) return { present: false }; \
      let exported = true; \
      try { await crypto.subtle.exportKey('raw', r.key); } catch (e) { exported = false; } \
      const text = Array.from(new Uint8Array(r.sealed), (b) => String.fromCharCode(b)).join(''); \
      return { present: true, fields: Object.keys(r).sort(), extractable: r.key.extractable, \
               algorithm: r.key.algorithm.name, exported, clear: text.includes(needle) }; \
    })().then(done, (e) => done({ error: String(e) }));";

/// Waits until the record the worker keeps is `present`, and returns
/// what the page read of it.
pub(crate) async fn kept_record(page: &Page, needle: &str, present: bool) -> Value {
    let deadline = std::time::Instant::now() + crate::page::STEP;
    loop {
        let read = page
            .browser
            .script_async(KEPT_RECORD, json!([needle]))
            .await;
        if read["present"].as_bool() == Some(present) {
            return read;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the kept record is not {present}: {read}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "provider_tests.rs"]
mod tests;
