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
