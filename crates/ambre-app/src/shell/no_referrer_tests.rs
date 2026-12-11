//! The page and its asset fetches send no referrer (`CANVAS-105`).

use wasm_bindgen_test::wasm_bindgen_test;

/// The page as Trunk reads it.
const PAGE: &str = include_str!("../../index.html");

/// An asset fetch asks for no referrer, by its value and by its policy.
#[wasm_bindgen_test]
fn an_asset_fetch_sends_no_referrer() {
    let init = ambre_canvas::host::asset_request();
    assert_eq!(init.get_referrer().as_deref(), Some(""));
    assert_eq!(
        init.get_referrer_policy(),
        Some(web_sys::ReferrerPolicy::NoReferrer)
    );
}

/// The page sets the policy for every other request it makes.
#[wasm_bindgen_test]
fn the_page_sets_no_referrer_for_every_request() {
    assert!(PAGE.contains(r#"<meta name="referrer" content="no-referrer">"#));
}
