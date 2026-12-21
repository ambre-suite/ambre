// ambre-app/src/route.rs
// ============================================================================
// URL routing (UI thread). Maps `window.location.pathname` to a `Route`:
//
//   /                  -> Landing   (document list + "new document")
//   /trame/<docid>     -> Doc { doc_type: Trame, document_id }
//   /prose/<docid>     -> Doc { doc_type: Prose, document_id }   (future)
//
// The document type lives in the path so the client knows which engine to boot
// before resolving the document. Navigation between routes is a CLIENT pushState
// (see `lib.rs`, `leptos_router`). The wgpu canvas, Logic thread and Sync worker
// are created once, and the active document is swapped in place. The worker's
// in-memory session keys survive a route change. This module is reduced to the
// pure path<->`Route` mapping reused by the router shell.
// ============================================================================

use ambre_bus::DocType;
use ambre_core::id::{Document, Id};
use ambre_core::{FixedBytes, InviterPin};

/// The page the URL resolves to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// Root: the document list / landing page.
    Landing,
    /// A specific document, with its type known from the path.
    Doc {
        doc_type: DocType,
        document_id: Id<Document>,
    },
}

impl Route {
    /// The routed document, if this is a document route.
    pub fn doc(&self) -> Option<(DocType, Id<Document>)> {
        match self {
            Route::Doc {
                doc_type,
                document_id,
            } => Some((*doc_type, *document_id)),
            Route::Landing => None,
        }
    }

    /// The document the route binds the engine to. A Murmure page binds none:
    /// it opens the channels its sidebar selects, never a document by address.
    pub fn document(&self) -> Option<(DocType, Id<Document>)> {
        self.doc()
            .filter(|(doc_type, _)| *doc_type != DocType::Murmure)
    }
}

/// What the per-frame route poll does on a route change. Each field acts on
/// the live engine: a document closes, a document opens, the canvas shows a
/// document or freezes. No field builds a second engine, so no route change
/// ends the first (`ARCH-010`, `ARCH-016`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The document the Logic thread closes.
    pub close: Option<Id<Document>>,
    /// The document the Logic thread opens.
    pub open: Option<(DocType, Id<Document>)>,
    /// The document the canvas shows, or `None` when it shows none: at home,
    /// or on a Murmure page.
    pub show: Option<Id<Document>>,
}

/// Whether the canvas renders on `route`. Home freezes it behind the
/// launcher. A page renders, a Murmure page too, though it binds no document:
/// its message list and its composer are drawn there.
pub fn cover(route: &Route) -> ambre_canvas::Cover {
    match route {
        Route::Landing => ambre_canvas::Cover::Launcher,
        Route::Doc { .. } => ambre_canvas::Cover::Document,
    }
}

/// The step from the previous route to the current one, or `None` when the
/// route did not change. A move inside one document opens nothing.
pub fn step(prev: Option<&Route>, cur: &Route) -> Option<Step> {
    if prev == Some(cur) {
        return None;
    }
    let prev_doc = prev.and_then(Route::document);
    let cur_doc = cur.document();
    let moved = prev_doc.map(|(_, id)| id) != cur_doc.map(|(_, id)| id);
    Some(Step {
        close: prev_doc.filter(|_| moved).map(|(_, id)| id),
        open: cur_doc.filter(|_| moved),
        show: cur_doc.map(|(_, id)| id),
    })
}

/// URL slug for a document type: the one word of the set. Inverse of
/// [`slug_to_type`].
fn type_slug(doc_type: DocType) -> &'static str {
    doc_type.as_str()
}

/// Parse a path slug back into a [`DocType`].
fn slug_to_type(slug: &str) -> Option<DocType> {
    // The settings document has no page: no view shows it
    // (`ambre-spec-user-settings.md`).
    slug.parse()
        .ok()
        .filter(|doc_type| *doc_type != DocType::Settings)
}

/// Resolve the current route from `window.location.pathname`.
///
/// Anything that does not parse cleanly (unknown type slug, malformed id) falls
/// back to [`Route::Landing`] rather than erroring.
pub fn current() -> Route {
    let Some(window) = web_sys::window() else {
        return Route::Landing;
    };
    let path = window.location().pathname().unwrap_or_default();
    parse(&path)
}

/// Pure path parser, split out for testability.
pub fn parse(path: &str) -> Route {
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    match (segments.next(), segments.next()) {
        (Some(type_slug), Some(id_str)) => {
            match (slug_to_type(type_slug), Id::<Document>::parse_str(id_str)) {
                (Some(doc_type), Ok(document_id)) => Route::Doc {
                    doc_type,
                    document_id,
                },
                _ => Route::Landing,
            }
        }
        _ => Route::Landing,
    }
}

/// The space a Murmure page shows first: the one its path names, as a space
/// of the home links to it (`CHROME-524`). The sidebar shows it while it is a
/// space of the user, else the first.
pub fn chosen_space(route: &Route) -> Option<Id<ambre_core::id::Space>> {
    match route.doc() {
        Some((DocType::Murmure, document_id)) => {
            Some(Id::<ambre_core::id::Space>::from_document(document_id))
        }
        _ => None,
    }
}

/// The fragment of an invite link, which the Murmure screen of a space reads too
/// (`SYNC-208`, `SYNC-209`).
pub use ambre_client_core::invite_link::{invite_fragment, inviter_in};

/// The inviter a Murmure page pins for the session: the pin `linked` its
/// fragment carries (`SYNC-236`). A Murmure page binds no document, so the pin roots
/// every Murmure open of the session (`SYNC-235`). Any other route pins the
/// open it drives instead (`SYNC-209`), and answers `None` here.
pub fn murmure_inviter(
    route: &Route,
    linked: Option<FixedBytes<InviterPin>>,
) -> Option<FixedBytes<InviterPin>> {
    match route.doc() {
        Some((DocType::Murmure, _)) => linked,
        Some((DocType::Prose | DocType::Trame | DocType::Toile | DocType::Settings, _)) | None => {
            None
        }
    }
}

/// The inviter's pin the fragment of `window.location` carries, or `None`
/// outside a browser.
pub fn current_inviter() -> Option<FixedBytes<InviterPin>> {
    inviter_in(&web_sys::window()?.location().hash().ok()?)
}

/// The fragment of the route a landed file opens on, so the page keeps the
/// history of that file for its own reading (`AUTHOR-045`).
pub const FROM_FILE: &str = "#from-file";

/// Whether the page opened on a file it just landed: the fragment is
/// [`FROM_FILE`]. A reload or a link without it reads `false`, and the
/// document then keeps the authors of the file hidden.
pub fn landed_from_file() -> bool {
    web_sys::window()
        .and_then(|window| window.location().hash().ok())
        .is_some_and(|hash| hash == FROM_FILE)
}

/// Drop [`FROM_FILE`] from the address, so a reload or a copied link does
/// not carry it.
pub fn forget_landing() {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(path) = window.location().pathname() else {
        return;
    };
    if let Ok(history) = window.history() {
        let _ = history.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&path));
    }
}

/// The canonical path for a document route (for example `/trame/<uuid>`).
pub fn doc_path(doc_type: DocType, document_id: Id<Document>) -> String {
    format!("/{}/{}", type_slug(doc_type), document_id)
}

/// Whether opening `target` from a page booted onto `booted` requires a
/// **full page reload** rather than an in-place `AppView::set_document` swap.
///
/// The booted canvas view is fixed per page load. `set_document` can swap the
/// document id **within the same app kind**, but cannot switch kinds (Trame,
/// Toile, Prose). So a target whose render kind differs from the booted kind must
/// hard-navigate (`location.set_href`) to re-boot the right `AppView`. A
/// same-kind target uses a router pushState that keeps the Sync worker/session
/// (`ambre-spec-launcher.md`, CHROME-039).
pub fn needs_reload(target: DocType, booted: DocType) -> bool {
    target != booted
}

/// The type of the view a page booted with. The landing route boots the
/// Trame view on a throwaway document.
pub fn booted_kind(route: &Route) -> DocType {
    route.doc().map_or(DocType::Trame, |(doc_type, _)| doc_type)
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`, so even this pure path<->Route
// mapping is only reachable on the wasm target. These run in the browser the
// crate's lib test configures (`just test-wasm`), and need no DOM.
/// The unit tests of this module.
#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
