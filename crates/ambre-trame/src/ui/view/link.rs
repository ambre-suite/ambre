//! The link a cell makes, and its follow (`TRAME-UI-238` to `TRAME-UI-242`).
//!
//! A cell that stores a web address as its link, or shows one, is a link.
//! The view never opens it: it hands the address to the host, whose one
//! opener every application shares (`UI-THREAD-017`). Following writes nothing to the document.

use super::*;
use ambre_core::{Point, Px, View};

impl TrameView {
    /// The web address the cell under `at` links to, if it links to one
    /// ([`link_of`](Self::link_of)).
    pub(super) fn link_at(&self, at: Point<Px<View>>) -> Option<ambre_core::LinkUrl> {
        self.link_of(self.state.cell_at(at)?)
    }

    /// The web address the cell at `pos` links to: the link it stores, else
    /// the text it shows when that text is a web address. A covered cell of a
    /// merged block reads its master, which carries the block's text and
    /// link. The rule is the host's, so what reads as a link is what the host
    /// opens (`TRAME-UI-238`).
    pub(super) fn link_of(&self, pos: CellPos) -> Option<ambre_core::LinkUrl> {
        let read = |cell: &crate::ui::grid::CellData| {
            if let Some(link) = cell
                .link
                .as_ref()
                .filter(|link| ambre_core::link::is_web_address(link.as_str()))
            {
                return Some(link.clone());
            }
            let text = cell.text.trim();
            ambre_core::link::is_web_address(text).then(|| ambre_core::LinkUrl::from(text))
        };
        match self.state.cell_cache.get(&pos) {
            // A cell with content of its own is no covered cell: no master
            // is looked for.
            Some(cell) if !cell.text.is_empty() || cell.link.is_some() => read(cell),
            _ => {
                let master = self.state.merge_master_at(pos)?.top_left;
                read(self.state.cell_cache.get(&master)?)
            }
        }
    }

    /// What the context menu offers for the link of the active cell
    /// (`TRAME-UI-245`). It opens a web address, and removes a stored link. The shell alone opens a menu.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(super) fn menu_link(&self) -> crate::ui::grid::MenuLink {
        use crate::ui::grid::MenuLink;
        let active = self.state.selection.anchor;
        let master = self
            .state
            .merge_master_at(active)
            .map_or(active, |block| block.top_left);
        let stored = self
            .state
            .cell_cache
            .get(&master)
            .is_some_and(|cell| cell.link.is_some());
        match (self.link_of(active).is_some(), stored) {
            (true, true) => MenuLink::Stored,
            (true, false) => MenuLink::Shown,
            (false, true) => MenuLink::Unopenable,
            (false, false) => MenuLink::None,
        }
    }

    /// Hand `url` to the shell, which opens it in a fresh tab through the
    /// host's one opener (`TRAME-UI-239`). The view reaches no address itself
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
    /// Each address the host stub was handed, in order (`TRAME-UI-239`).
    pub(super) static FOLLOWED: std::cell::RefCell<Vec<ambre_core::LinkUrl>> =
        const { std::cell::RefCell::new(Vec::new()) };
}
