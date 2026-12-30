//! A peer wrote the address, so the host opens a web address alone. The
//! fresh tab can neither reach back nor learn where it came from.

/// Open a web address in a fresh tab with `noopener,noreferrer`. The page can
/// neither reach back into this window nor learn where it came from. A
/// followed Toile, Prose or Trame link and a clicked Murmure link all open
/// through it, the one opener of the suite (`UI-THREAD-017`).
///
/// A peer wrote the address, and each application checks it at its read.
/// The host still opens a web address alone, by the rule of
/// [`ambre_core::link::is_web_address`] that each link model reads too. Any
/// other scheme could run a script or start another program, so it opens
/// nothing.
pub(crate) fn open_address(url: &ambre_core::LinkUrl) {
    if !ambre_core::link::is_web_address(url.as_str()) {
        tracing::warn!("Ambre: a link that is no web address was not opened");
        return;
    }
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target_and_features(
            url.as_str(),
            "_blank",
            "noopener,noreferrer",
        );
    }
}

/// The message `url` names, when it is a link of this page's own origin
/// (the Murmure message links spec). Such a link opens in the page. A peer wrote it, and it
/// holds identifiers alone.
pub(crate) fn message_link_in(
    url: &ambre_core::LinkUrl,
) -> Option<ambre_murmure::ui::message_link::MessageLink> {
    let origin = web_sys::window()?.location().origin().ok()?;
    ambre_murmure::ui::message_link::MessageLink::read_address(url.as_str(), &origin)
}

/// Put the address of `path` on the clipboard, on the origin of the page. The
/// user reads `said` once the browser took it, or that it did not.
pub(crate) fn copy_address(path: &str, toasts: ambre_chrome::Toasts, said: String) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(origin) = window.location().origin() else {
        return;
    };
    let written = window
        .navigator()
        .clipboard()
        .write_text(&format!("{origin}{path}"));
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(written).await {
            Ok(_) => toasts.success(said),
            Err(_) => toasts.error(ambre_chrome::commands::tr!("The link was not copied.")),
        }
    });
}

/// Open the empty window the presenter view of a board fills
/// (toile-presentation). It opens no address: the page mounts the window's
/// content itself, so nothing a peer wrote is opened here. The name makes a
/// second request reuse the window.
pub(crate) fn open_presenter_window() -> Option<web_sys::Window> {
    web_sys::window()?
        .open_with_url_and_target_and_features(
            "",
            "ambre-presenter-view",
            "popup,width=1180,height=760",
        )
        .ok()
        .flatten()
}

/// Open Murmure in a tab of its own, for a call answered on another page (the Murmure calls
/// spec, the ring). Its address is this constant, which names no space and no channel
/// (`ZK-074`). The tab keeps its opener: the browser copies the storage of a tab, which holds
/// the call, into a tab that has one alone.
pub(crate) fn open_murmure_tab() -> Option<web_sys::Window> {
    web_sys::window()?
        .open_with_url_and_target("/murmure", "_blank")
        .ok()
        .flatten()
}
