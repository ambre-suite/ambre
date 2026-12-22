//! The link a cell makes, and its follow (`TRAME-UI-215` to `TRAME-UI-218`).
//!
//! A cell that shows a web address is a link. The view never opens it: it
//! hands the address to the host, whose one opener every application shares
//! (`UI-THREAD-017`). Following writes nothing to the document.

use super::*;
use ambre_core::{Point, Px, View};

impl TrameView {
    /// The web address the cell under `at` shows, if it shows one. A covered
    /// cell of a merged block reads its master, which shows the block's
    /// text. The rule is the host's, so what reads as a link is what the
    /// host opens (`TRAME-UI-215`).
    pub(super) fn link_at(&self, at: Point<Px<View>>) -> Option<ambre_core::LinkUrl> {
        let pos = self.state.cell_at(at)?;
        let shown = |pos: CellPos| {
            self.state
                .cell_cache
                .get(&pos)
                .map(|cell| cell.text.trim())
                .filter(|text| !text.is_empty())
        };
        let text = shown(pos).or_else(|| shown(self.state.merge_master_at(pos)?.top_left))?;
        ambre_core::link::is_web_address(text).then(|| ambre_core::LinkUrl::from(text))
    }

    /// Hand `url` to the shell, which opens it in a fresh tab through the
    /// host's one opener (`TRAME-UI-216`). The view reaches no address itself
    /// (`UI-THREAD-052`).
    #[cfg(target_arch = "wasm32")]
    pub(super) fn follow_link(&self, url: ambre_core::LinkUrl) {
        self.followed.set(Some(url));
    }

    /// Host build: no shell to hand the address to. A test reads what the
    /// shell would have been handed.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn follow_link(&self, url: ambre_core::LinkUrl) {
        #[cfg(test)]
        FOLLOWED.with(|followed| followed.borrow_mut().push(url));
        #[cfg(not(test))]
        let _ = url;
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
thread_local! {
    /// Each address the host stub was handed, in order (`TRAME-UI-216`).
    pub(super) static FOLLOWED: std::cell::RefCell<Vec<ambre_core::LinkUrl>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
