use openidconnect::core::{CoreClient, CoreProviderMetadata};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, RedirectUrl, Scope, TokenResponse,
};

use super::*;
use crate::relay::Relay;

/// A client of the provider at `issuer`, as the relay discovers one.
async fn discover(
    issuer: &str,
    http: &reqwest::Client,
) -> CoreClient<
    openidconnect::EndpointSet,
    openidconnect::EndpointNotSet,
    openidconnect::EndpointNotSet,
    openidconnect::EndpointNotSet,
    openidconnect::EndpointMaybeSet,
    openidconnect::EndpointMaybeSet,
> {
    let metadata = CoreProviderMetadata::discover_async(
        IssuerUrl::new(issuer.to_owned()).expect("the issuer"),
        http,
    )
    .await
    .expect("the provider is discovered");
    CoreClient::from_provider_metadata(
        metadata,
        ClientId::new(CLIENT_ID.to_owned()),
        Some(ClientSecret::new(CLIENT_SECRET.to_owned())),
    )
    .set_redirect_uri(
        RedirectUrl::new("http://localhost/signin/google".to_owned()).expect("a redirect"),
    )
}

/// `PROOF-020`: two people sign in at the provider at once, each under the
/// code and the verifier of their own authorization. The relay's client
/// verifies each identity token against the published key and the
/// one-time value, and reads that person's subject, verified address and
/// name. A code is good once, and only under its own verifier.
#[tokio::test]
async fn each_person_signs_in_at_the_provider_under_a_verified_identity() {
    let provider = Provider::spawn().await;
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("an HTTP client");
    let client = discover(&provider.issuer, &http).await;
    let http = &http;
    let authorize = |person: &str| {
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, _, nonce) = client
            .authorize_url(
                openidconnect::core::CoreAuthenticationFlow::AuthorizationCode,
                CsrfToken::new_random,
                Nonce::new_random,
            )
            .add_scope(Scope::new("email".to_owned()))
            .set_pkce_challenge(challenge)
            .url();
        (provider.authorize(url.as_str(), person), verifier, nonce)
    };
    let exchange = |code: &str, verifier: PkceCodeVerifier| {
        let request = client
            .exchange_code(AuthorizationCode::new(code.to_owned()))
            .expect("a token endpoint")
            .set_pkce_verifier(verifier);
        async move { request.request_async(http).await }
    };

    let (ada_code, ada_verifier, ada_nonce) = authorize("ada");
    let (bob_code, bob_verifier, bob_nonce) = authorize("bob");
    for (person, code, verifier, nonce) in [
        ("bob", &bob_code, bob_verifier, bob_nonce),
        ("ada", &ada_code, ada_verifier, ada_nonce),
    ] {
        let answer = exchange(code, verifier)
            .await
            .expect("the code is exchanged");
        let claims = answer
            .id_token()
            .expect("an identity token")
            .claims(&client.id_token_verifier(), &nonce)
            .expect("the identity token verifies");
        assert_eq!(claims.subject().as_str(), format!("belt-{person}"));
        assert_eq!(
            claims.email().map(|e| e.as_str().to_owned()),
            Some(format!("{person}@{EMAIL_DOMAIN}"))
        );
        assert_eq!(claims.email_verified(), Some(true));
        let name = claims
            .name()
            .and_then(|n| n.get(None))
            .map(|n| n.as_str().to_owned());
        assert_eq!(name.as_deref(), Some(person));
    }

    let (again, _, _) = authorize("ada");
    let replayed = exchange(&ada_code, PkceCodeVerifier::new("x".repeat(43))).await;
    assert!(replayed.is_err(), "a code is good once");
    let other = PkceCodeVerifier::new("a-verifier-the-authorization-never-made-0123".into());
    assert!(
        exchange(&again, other).await.is_err(),
        "a code under another verifier"
    );
}

/// `PROOF-020`, `SRV-322`, in the browser: a relay configured with the
/// provider as its issuer signs a page in. The page runs the exchange of a
/// provider return, and sets up the keys of the new account. The document
/// list then shows under the person's name. The stand-in of the belt would
/// read the code as a name, and show the list under that code instead.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_page_signs_in_through_the_provider_of_the_belt() {
    let provider = Provider::spawn().await;
    let relay = Arc::new(Relay::start_with(&provider.relay_env()).await);
    let page = Page::home(relay).await;
    let person = format!("ada-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
    sign_in(&page, &provider, &person).await;
}

/// `PROOF-020`: the page of a phone stores the state of its sign-in under
/// the key the page reads back. It then opens the return on its own origin.
/// The code and the state reach the address encoded.
#[test]
fn the_page_of_a_phone_stores_the_state_and_opens_the_return() {
    let page = return_page("code-1", "a+b/c=");
    assert!(
        page.contains("sessionStorage.setItem('ambre.signin.state', \"a+b/c=\");"),
        "{page}"
    );
    assert!(
        page.contains("location.replace(\"/signin/google?code=code-1&state=a%2Bb%2Fc%3D\")"),
        "{page}"
    );
    assert_eq!(
        return_address("https://host:8443", "c", "s"),
        "https://host:8443/signin/google?code=c&state=s"
    );
}

/// A name no other test signs in under: the relays of a run share one
/// database.
fn person(name: &str) -> String {
    format!("{name}-{}", &uuid::Uuid::new_v4().simple().to_string()[..8])
}

/// Copies the record the worker keeps into a database of the belt, or
/// back: `from` and `to` name the two places.
const COPY_RECORD: &str = "const done = arguments[arguments.length - 1]; \
    const [from, to] = arguments; \
    const db = (name, upgrade) => new Promise((ok, ko) => { \
      const r = indexedDB.open(name, 1); r.onupgradeneeded = () => upgrade(r.result); \
      r.onsuccess = () => ok(r.result); r.onerror = () => ko(r.error); }); \
    const store = (d) => d.objectStoreNames.contains('session') || d.createObjectStore('session'); \
    (async () => { \
      const source = await db(from, store); const target = await db(to, store); \
      const record = await new Promise((ok, ko) => { \
        const g = source.transaction('session').objectStore('session').get('kept'); \
        g.onsuccess = () => ok(g.result); g.onerror = () => ko(g.error); }); \
      if (!record) return 'none'; \
      await new Promise((ok, ko) => { \
        const t = target.transaction('session', 'readwrite'); \
        t.objectStore('session').put(record, 'kept'); \
        t.oncomplete = () => ok(); t.onerror = () => ko(t.error); }); \
      source.close(); target.close(); return 'copied'; \
    })().then(done, (e) => done(String(e)));";

/// `SRV-323`, `ZK-051`, in the browser: once a provider session is set
/// up, the worker keeps one record of three fields. Its key is an AES-GCM
/// key that cannot be exported, and the sealed bytes hold no address of
/// the person in the clear. A reload then signs the same person in by a
/// renewal of the kept token, with no request to the provider routes.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_reload_resumes_the_session_with_no_provider_round_trip() {
    let provider = Provider::spawn().await;
    let relay = Arc::new(Relay::start_with(&provider.relay_env()).await);
    let page = Page::home(relay).await;
    let person = person("ada");
    sign_in(&page, &provider, &person).await;

    let email = format!("{person}@{EMAIL_DOMAIN}");
    let record = kept_record(&page, &email, true).await;
    assert_eq!(
        record,
        json!({ "present": true, "fields": ["iv", "key", "sealed"], "extractable": false,
                "algorithm": "AES-GCM", "exported": false, "clear": false }),
    );

    let before = crate::serve::asked().len();
    page.browser.goto(&format!("{}/", page.origin)).await;
    crate::account::wait_list(&page, &person).await;
    let asked = crate::serve::asked().split_off(before);
    assert!(
        asked.iter().any(|path| path == "/api/auth/refresh"),
        "the reload renewed no kept token: {asked:?}"
    );
    assert!(
        !asked
            .iter()
            .any(|path| path.starts_with("/api/auth/google")),
        "the reload went through the provider: {asked:?}"
    );
}

/// `SRV-324`, `SRV-326`, in the browser: a sign-out erases the record.
/// A copy of it taken before the sign-out opens nothing after it. Put
/// back, the next boot presents its refresh token, and the relay refuses
/// the revoked token. The worker then erases the record again. The page
/// stays on the sign-in screen.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_sign_out_leaves_nothing_that_opens() {
    let provider = Provider::spawn().await;
    let relay = Arc::new(Relay::start_with(&provider.relay_env()).await);
    let page = Page::home(relay).await;
    let person = person("ada");
    sign_in(&page, &provider, &person).await;
    kept_record(&page, "", true).await;
    let copy = page
        .browser
        .script_async(COPY_RECORD, json!(["ambre-session", "belt-stash"]))
        .await;
    assert_eq!(copy, json!("copied"));

    crate::account::follow(&page, ".ambre-sign-out").await;
    let signed_out = "return !!document.querySelector('.ambre-signin') \
         && !document.querySelector('.ambre-landing-user');";
    page.browser
        .wait_for("the sign-in screen", signed_out, crate::page::BOOT)
        .await;
    kept_record(&page, "", false).await;

    let back = page
        .browser
        .script_async(COPY_RECORD, json!(["belt-stash", "ambre-session"]))
        .await;
    assert_eq!(back, json!("copied"));
    let before = crate::serve::asked().len();
    page.browser.goto(&format!("{}/", page.origin)).await;
    kept_record(&page, "", false).await;
    let asked = crate::serve::asked().split_off(before);
    assert!(
        asked.iter().any(|path| path == "/api/auth/refresh"),
        "the boot presented no kept token: {asked:?}"
    );
    page.browser
        .wait_for("the sign-in screen", signed_out, crate::page::BOOT)
        .await;
}
