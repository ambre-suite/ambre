// ambre-app/src/signin.rs
// ============================================================================
// Provider sign-in on the UI thread (`ambre-spec-launcher.md` section 1.6).
//
// The page never speaks to the relay here. The control asks the Sync worker
// for the provider's address, and the page follows it (`CHROME-095`). The
// provider sends the browser back to `/signin/<provider>?code=..&state=..`,
// which the page reads once at boot and hands to the Sync worker. That worker
// exchanges it and keeps the tokens (`CHROME-096`). The page holds only the
// `state` it was handed, to refuse a return it did not start (`CHROME-101`).
// ============================================================================

/// sessionStorage key holding the `state` of the sign-in this tab started.
const PENDING_STATE_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.signin.state");

/// The path prefix the provider returns to. The deployment registers
/// `/signin/<provider>` as the provider's redirect address.
const RETURN_PREFIX: &str = "/signin/";

/// A return from the provider, as read from the page's address. Its code and
/// state are secrets, so it derives no `PartialEq`: the state compares in
/// constant time, through [`ambre_core::Credential::matches`].
#[derive(Debug, Clone)]
pub(crate) struct ProviderReturn {
    pub provider: ambre_core::OidcProvider,
    pub code: ambre_core::Credential<ambre_core::OidcCode>,
    pub state: ambre_core::Credential<ambre_core::OidcState>,
}

/// Whether `path` is a provider return address, whatever its query.
pub(crate) fn is_return_path(path: &str) -> bool {
    path.starts_with(RETURN_PREFIX)
}

/// Read a provider return from a path and its query string. The path must be
/// `/signin/<provider>`, for a provider of the closed set. The query must carry
/// both a `code` and a `state`. Otherwise the result is `None`. A
/// provider that answers an error carries no code. A crafted link that names
/// no provider reaches no worker.
pub(crate) fn parse_return(path: &str, query: &str) -> Option<ProviderReturn> {
    let provider = path.strip_prefix(RETURN_PREFIX)?;
    let provider = provider.strip_suffix('/').unwrap_or(provider);
    let provider = ambre_core::OidcProvider::parse(provider)?;
    let params = web_sys::UrlSearchParams::new_with_str(query).ok()?;
    let code = params.get("code").filter(|c| !c.is_empty())?;
    let state = params.get("state").filter(|s| !s.is_empty())?;
    Some(ProviderReturn {
        provider,
        code: ambre_core::Credential::new(code),
        state: ambre_core::Credential::new(state),
    })
}

/// Accept a return only if it carries the state this tab was handed
/// (`CHROME-101`). A return the tab did not start is a login forged by a third
/// party, and would sign the person in as someone else.
pub(crate) fn accept_return(
    ret: ProviderReturn,
    pending: Option<ambre_core::Credential<ambre_core::OidcState>>,
) -> Option<ProviderReturn> {
    pending
        .is_some_and(|pending| pending.matches(&ret.state))
        .then_some(ret)
}

/// The issuer of the `oidc` provider, as the client build names it in
/// `AMBRE_OIDC_ISSUER`. The build, never the relay, names it. So a relay
/// still cannot send the sign-in to a host of its choice (`CHROME-139`).
const BUILD_ISSUER: Option<&str> = option_env!("AMBRE_OIDC_ISSUER");

/// The issuer the client build names, when it is an `https` address.
fn build_issuer() -> Option<web_sys::Url> {
    BUILD_ISSUER
        .and_then(|text| web_sys::Url::new(text).ok())
        .filter(|issuer| issuer.protocol() == "https:")
}

/// The provider the sign-in offers: the `oidc` provider when the client build
/// names its issuer, Google otherwise (`ambre-spec-session.md` section 3).
pub(crate) fn offered_provider() -> ambre_core::OidcProvider {
    match build_issuer() {
        Some(_) => ambre_core::OidcProvider::Oidc,
        None => ambre_core::OidcProvider::Google,
    }
}

/// Whether `url` may be followed: an `https` address on the authorization
/// host of a provider the client knows. The host of the `oidc` provider is the
/// host of the issuer the build names, port included. The address is data
/// from the relay. A `javascript:` one would run in this page's origin. Any
/// other host would show a page of the relay's choice where the user expects
/// the provider's password prompt (`CHROME-139`).
pub(crate) fn is_followable(url: &ambre_core::Opaque<ambre_core::ProviderUrls>) -> bool {
    web_sys::Url::new(url.as_str()).is_ok_and(|u| {
        u.protocol() == "https:"
            && ambre_core::OidcProvider::ALL.iter().any(|provider| {
                match provider.authorization_host() {
                    Some(host) => u.host() == host,
                    None => build_issuer().is_some_and(|issuer| issuer.host() == u.host()),
                }
            })
    })
}

/// Follow the provider's address: remember its `state` for the return, then
/// `navigate` there (`CHROME-095`). Refused, and nothing remembered, unless the
/// address is followable.
pub(crate) fn follow_address(
    url: &ambre_core::Opaque<ambre_core::ProviderUrls>,
    state: &ambre_core::Credential<ambre_core::OidcState>,
    navigate: impl FnOnce(&ambre_core::Opaque<ambre_core::ProviderUrls>),
) -> bool {
    if !is_followable(url) {
        tracing::warn!("Sign-in: the relay answered an address off every provider host");
        return false;
    }
    let Some(storage) = session_storage() else {
        return false;
    };
    if state
        .present_state(|text| storage.set_item(PENDING_STATE_KEY.as_str(), text))
        .is_err()
    {
        return false;
    }
    navigate(url);
    true
}

/// What the page booted on, as a provider return.
#[derive(Debug)]
pub(crate) enum BootReturn {
    /// The page booted on no return address.
    None,
    /// A return this tab started, with its code.
    Accepted(ProviderReturn),
    /// A return this tab did not start, or one that carries an error or no
    /// code: the sign-in did not finish (`CHROME-101`, `CHROME-560`).
    Dropped,
}

/// The return this page booted on. It is read once, and the remembered state
/// is cleared. The address becomes `/`, so the code neither lingers in the
/// history nor replays on a reload.
pub(crate) fn take_boot_return() -> BootReturn {
    let Some(window) = web_sys::window() else {
        return BootReturn::None;
    };
    let location = window.location();
    let Ok(path) = location.pathname() else {
        return BootReturn::None;
    };
    if !is_return_path(&path) {
        return BootReturn::None;
    }
    let query = location.search().unwrap_or_default();
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some("/"));
    }
    let pending = take_pending_state();
    match parse_return(&path, &query).and_then(|ret| accept_return(ret, pending)) {
        Some(ret) => BootReturn::Accepted(ret),
        None => {
            tracing::warn!(
                "Sign-in: dropped a provider return that carried no code this tab started"
            );
            BootReturn::Dropped
        }
    }
}

/// The page's part of a sign-out the Sync worker confirmed (`CHROME-107`,
/// `CHROME-108`). What would sign someone in at the next boot is forgotten,
/// then `reload` replaces the page with a fresh boot of home. A new page holds
/// nothing of the session the old one showed, which no list of signals to
/// reset could promise. The fresh boot reads `exit` once, and says why
/// nobody is signed in.
pub(crate) fn leave_session(exit: crate::keys_gate::Exit, reload: impl FnOnce()) {
    crate::dev_login::forget_user();
    // The device store keeps no choice that names the account or a contact
    // past the session (`RESID-043`, audit `W416`).
    crate::host::forget_choices();
    crate::platform::forget_volumes();
    let _ = take_pending_state();
    crate::before_home::forget_pick();
    if let Some(storage) = session_storage() {
        let _ = storage.set_item(EXIT_KEY.as_str(), exit.word());
    }
    reload();
}

/// sessionStorage key of the exit the next boot of this tab explains.
const EXIT_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.signin.exit");

/// Reads and clears the exit the last page of this tab left: one boot
/// explains it.
pub(crate) fn take_exit() -> Option<crate::keys_gate::Exit> {
    let storage = session_storage()?;
    let word = storage.get_item(EXIT_KEY.as_str()).ok().flatten();
    let _ = storage.remove_item(EXIT_KEY.as_str());
    crate::keys_gate::Exit::of(&word?)
}

/// sessionStorage key of a language picked before a session. The storage of
/// the tab outlives the round trip to the provider, and no closed tab
/// (`SETTINGS-064`).
const PICK_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.signin.language");

/// Records a language picked before a session, apart from the boot hint.
pub(crate) fn keep_pick(picked: &ambre_client_core::DocumentLocale) {
    if let (Some(storage), Some(tag)) = (session_storage(), picked.as_str()) {
        let _ = storage.set_item(PICK_KEY.as_str(), tag);
    }
}

/// Reads and clears the pick record: one session takes it.
pub(crate) fn take_pick() -> Option<ambre_client_core::DocumentLocale> {
    let storage = session_storage()?;
    let tag = storage.get_item(PICK_KEY.as_str()).ok().flatten();
    let _ = storage.remove_item(PICK_KEY.as_str());
    ambre_client_core::DocumentLocale::parse(&tag?).ok()
}

/// Tells the next page of this tab an identifier, such as the document this
/// one created (`CHROME-750`) or the call it hands on (the Murmure calls spec, the ring). The
/// storage of the tab has this one owner (`UI-THREAD-004`).
pub(crate) fn keep_id<K: ambre_core::id::UuidEntity>(
    key: &ambre_core::StaticKey<ambre_core::StorageKeys>,
    id: ambre_core::Id<K>,
) {
    if let Some(storage) = session_storage() {
        let _ = storage.set_item(key.as_str(), &id.to_string());
    }
}

/// Reads and clears what [`keep_id`] left under `key`.
pub(crate) fn take_id<K: ambre_core::id::UuidEntity>(
    key: &ambre_core::StaticKey<ambre_core::StorageKeys>,
) -> Option<ambre_core::Id<K>> {
    let storage = session_storage()?;
    let kept = storage.get_item(key.as_str()).ok().flatten();
    let _ = storage.remove_item(key.as_str());
    ambre_core::Id::parse_str(&kept?).ok()
}

fn session_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

/// Read and clear the remembered state: one return per sign-in.
fn take_pending_state() -> Option<ambre_core::Credential<ambre_core::OidcState>> {
    let storage = session_storage()?;
    let state = storage.get_item(PENDING_STATE_KEY.as_str()).ok().flatten();
    let _ = storage.remove_item(PENDING_STATE_KEY.as_str());
    state.map(ambre_core::Credential::new)
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`; these run in headless Chrome
// through `just test-wasm`.
/// The unit tests of this module.
#[cfg(test)]
#[path = "signin_tests.rs"]
mod tests;
