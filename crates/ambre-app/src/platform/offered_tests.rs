//! The comparison of the running build with the one the server offers.

use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

fn page(names: &[&str]) -> ambre_core::Payload<ServedPage> {
    let links: String = names
        .iter()
        .map(|name| format!("<link rel=\"modulepreload\" href=\"{name}\">"))
        .collect();
    ambre_core::Payload::new(links.into_bytes())
}

/// `CHROME-754`: a reload is offered unless the server serves every file of
/// the build the page runs. A page that names no file cannot tell.
#[wasm_bindgen_test]
fn a_reload_is_offered_unless_the_server_serves_this_build() {
    let document = web_sys::window().unwrap().document().unwrap();
    let running: Vec<web_sys::HtmlLinkElement> = ["/app-1.js", "/app-1.wasm"]
        .iter()
        .map(|name| {
            let link = document.create_element("link").unwrap();
            link.set_attribute("href", name).unwrap();
            link.dyn_into().unwrap()
        })
        .collect();
    let same = page(&["/app-1.js", "/app-1.wasm"]);
    let half = page(&["/app-1.js", "/app-2.wasm"]);
    assert_eq!(compared(&running, &same), Offered::Same);
    assert_eq!(compared(&running, &half), Offered::Maybe);
    assert_eq!(compared(&running, &page(&[])), Offered::Maybe);
    assert_eq!(compared(&[], &same), Offered::Maybe);
}
