//! Whether the server offers a newer build than the one this page runs.

use wasm_bindgen::JsCast;

/// What a reload of the page would bring.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Offered {
    /// Another build, or no answer says otherwise.
    #[default]
    Maybe,
    /// The build this page runs already.
    Same,
}

/// Ask the server for its page, and compare the files it names with the ones
/// this page runs. The name of each carries the digest of what it holds.
pub(crate) async fn offered_build() -> Offered {
    let page = ambre_core::StaticKey::new("/");
    let Some(served) = ambre_canvas::host::fetch_bytes(page).await else {
        return Offered::Maybe;
    };
    compared(&running(), &ambre_core::Payload::new(served))
}

/// The page the server serves, as it left it.
enum ServedPage {}

impl ambre_core::PayloadKind for ServedPage {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ServedPage");
}

/// The files of the build this page runs, as its own head names them.
fn running() -> Vec<web_sys::HtmlLinkElement> {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return Vec::new();
    };
    let Ok(links) = document.query_selector_all("link[rel=modulepreload], link[rel=preload]")
    else {
        return Vec::new();
    };
    (0..links.length())
        .filter_map(|at| links.get(at)?.dyn_into().ok())
        .collect()
}

/// A page that names no build of its own, as under a test, tells nothing.
fn compared(
    running: &[web_sys::HtmlLinkElement],
    served: &ambre_core::Payload<ServedPage>,
) -> Offered {
    let served = String::from_utf8_lossy(served.as_bytes());
    let named = |link: &web_sys::HtmlLinkElement| {
        link.get_attribute("href")
            .is_some_and(|href| served.contains(&href))
    };
    if !running.is_empty() && running.iter().all(named) {
        Offered::Same
    } else {
        Offered::Maybe
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "offered_tests.rs"]
mod tests;
