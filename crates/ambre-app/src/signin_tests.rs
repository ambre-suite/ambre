use super::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

fn state(text: &str) -> ambre_core::Credential<ambre_core::OidcState> {
    ambre_core::Credential::new(text.to_owned())
}

/// A return as its parts read, for a test that compares two.
fn read(ret: Option<ProviderReturn>) -> Option<(ambre_core::OidcProvider, String, String)> {
    ret.map(|ret| {
        (
            ret.provider,
            ret.code.secret().expose().clone(),
            ret.state.secret().expose().clone(),
        )
    })
}

/// A state as its text reads.
fn text(state: Option<ambre_core::Credential<ambre_core::OidcState>>) -> Option<String> {
    state.map(|state| state.secret().expose().clone())
}

fn google(state: &str) -> ProviderReturn {
    ProviderReturn {
        provider: ambre_core::OidcProvider::Google,
        code: ambre_core::Credential::new("4/0Ab".to_owned()),
        state: ambre_core::Credential::new(state.to_owned()),
    }
}

/// A provider return is read from its path and query, the code decoded;
/// any other address, or an error return, is none (`CHROME-096`).
#[wasm_bindgen_test]
fn a_provider_return_is_read_from_its_address() {
    assert_eq!(
        read(parse_return(
            "/signin/google",
            "?code=4%2F0Ab&state=st1&scope=email"
        )),
        read(Some(google("st1")))
    );
    assert_eq!(
        read(parse_return("/signin/google/", "?state=st1&code=4%2F0Ab")),
        read(Some(google("st1")))
    );
    assert!(parse_return("/signin/google", "?error=access_denied&state=st1").is_none());
    assert!(parse_return("/signin/google", "?code=c").is_none());
    assert!(parse_return("/signin/..%2Fkeys", "?code=c&state=s").is_none());
    assert!(parse_return("/signin/Google", "?code=c&state=s").is_none());
    assert!(parse_return("/trame/x", "?code=c&state=s").is_none());
    assert!(is_return_path("/signin/google"));
    assert!(!is_return_path("/"));
}

/// A return is accepted only with the state this tab was handed
/// (`CHROME-101`).
#[wasm_bindgen_test]
fn a_return_this_tab_did_not_start_is_refused() {
    assert_eq!(
        read(accept_return(google("st1"), Some(state("st1")))),
        read(Some(google("st1")))
    );
    assert!(accept_return(google("st1"), Some(state("st2"))).is_none());
    assert!(accept_return(google("st1"), None).is_none());
}

/// `CHROME-560`: a return that carries an error, or one this tab did not
/// start, is dropped, and the address becomes `/`. An address that is no
/// return is none.
#[wasm_bindgen_test]
fn a_return_with_an_error_or_from_another_tab_is_dropped() {
    let window = web_sys::window().unwrap();
    let location = window.location();
    // The whole address, its fragment included: the runner's address carries
    // one, and the tests after this one need the page as they found it.
    let kept = format!(
        "{}{}{}",
        location.pathname().unwrap(),
        location.search().unwrap(),
        location.hash().unwrap()
    );
    let history = window.history().unwrap();
    let land = |address: &str| {
        history
            .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(address))
            .unwrap();
    };
    let _ = take_pending_state();
    for address in [
        "/signin/google?error=access_denied&state=st1",
        "/signin/google?code=4%2F0Ab&state=st1",
    ] {
        land(address);
        assert!(
            matches!(take_boot_return(), BootReturn::Dropped),
            "{address} was not dropped"
        );
        assert_eq!(location.pathname().unwrap(), "/");
    }
    session_storage()
        .unwrap()
        .set_item(PENDING_STATE_KEY.as_str(), "st1")
        .unwrap();
    land("/signin/google?code=4%2F0Ab&state=st1");
    assert!(matches!(take_boot_return(), BootReturn::Accepted(_)));
    land("/");
    assert!(matches!(take_boot_return(), BootReturn::None));
    land(&kept);
}

/// Following the address remembers its state for the return and sends the
/// browser there (`CHROME-095`). An address that is not `https` is
/// refused, and so is one off the provider's authorization host
/// (`CHROME-139`).
#[wasm_bindgen_test]
fn the_provider_address_is_followed_and_its_state_kept() {
    let _ = take_pending_state();
    let mut went = None;
    let address = "https://accounts.google.com/o/oauth2/v2/auth?state=st9";
    let url = ambre_core::Opaque::<ambre_core::ProviderUrls>::new(address.to_owned());
    assert!(follow_address(&url, &state("st9"), |u| went = Some(u.as_str().to_owned())));
    assert_eq!(went.as_deref(), Some(address));
    assert_eq!(text(take_pending_state()).as_deref(), Some("st9"));
    assert!(take_pending_state().is_none(), "a state serves one return");

    for bad in [
        "javascript:alert(1)",
        "http://accounts.google.com/",
        "/api/auth",
        "https://accounts.example.org/o/oauth2/auth",
        "https://accounts.google.com.evil.example/o/oauth2/auth",
        "https://accounts.google.com@evil.example/",
        "https://accounts.google.com:8443/o/oauth2/auth",
    ] {
        let mut went = false;
        assert!(
            !follow_address(
                &ambre_core::Opaque::<ambre_core::ProviderUrls>::new(bad.to_owned()),
                &state("st9"),
                |_| went = true
            ),
            "{bad} was followed"
        );
        assert!(!went);
        assert!(take_pending_state().is_none());
    }
}

/// A confirmed sign-out forgets the user the next boot would sign in,
/// and replaces the page with a fresh boot of home (`CHROME-107`,
/// `CHROME-108`). The device store keeps no key that names someone
/// (`RESID-043`).
#[wasm_bindgen_test]
fn a_sign_out_forgets_the_user_and_boots_home_afresh() {
    #[cfg(feature = "dev-login")]
    crate::dev_login::remember_user(
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("ada").unwrap(),
    );
    session_storage()
        .unwrap()
        .set_item(PENDING_STATE_KEY.as_str(), "st1")
        .unwrap();
    // A choice of an embed and the volumes of a call each name someone
    // (`RESID-043`).
    let local = web_sys::window().unwrap().local_storage().unwrap().unwrap();
    let choice = "ambre.embed-site.0123456789abcdef0123456789abcdef.example.org";
    let volumes = ambre_murmure::ui::call_volumes::Volumes::storage_key();
    local.set_item(choice, "allow").unwrap();
    local.set_item(volumes.as_str(), "a=0.5").unwrap();
    let mut reloaded = false;
    leave_session(crate::keys_gate::Exit::EndedElsewhere, || reloaded = true);
    assert!(reloaded, "the page boots afresh");
    assert_eq!(
        take_exit(),
        Some(crate::keys_gate::Exit::EndedElsewhere),
        "the fresh boot says why (`CHROME-656`)"
    );
    assert_eq!(take_exit(), None, "and one boot alone");
    assert_eq!(
        local.get_item(choice).unwrap(),
        None,
        "the embed choice goes"
    );
    assert_eq!(
        local.get_item(volumes.as_str()).unwrap(),
        None,
        "the volumes go"
    );
    #[cfg(feature = "dev-login")]
    assert_eq!(crate::dev_login::stored_user(), None);
    assert!(take_pending_state().is_none());
}
