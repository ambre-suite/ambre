// ambre-app/src/lib.rs
// ============================================================================
// Launcher -- the cdylib entry point (#[wasm_bindgen(start)]), running on the
// page's main JS thread (the UI thread).
//
// SPA model (ambre-spec-architecture): the ENGINE is created once and lives for
// the whole session. That is the inter-thread queues, the Logic thread, the
// Sync worker, the local-persistence store, and the wgpu canvas. A
// `leptos_router` shell drives a CLIENT-side route: pushState, no full page
// load. Navigating between the document list and a document only swaps the
// canvas's active document in place (`DocSwitcher`). The Sync worker keeps its
// in-memory session keys across a navigation.
//
//   - UI (this main thread) + Logic (a `wasm_thread` worker) share this Main
//     wasm instance's memory and talk over `ambre_bus::conduit` queues.
//   - Sync is a SEPARATE wasm instance in its own Web Worker (own memory),
//     spawned here via `web_sys::Worker` and reached over `postMessage`. The
//     main thread relays Logic<->Sync traffic in the single switchboard.
//   - The Leptos shell mounts once: the AppShell chrome (which owns the
//     `<canvas>`) plus a landing overlay shown on the `/` route.
//   - One route-independent rAF loop (the canvas host's) runs the switchboard AND the dispatcher, whatever the route. It is paused, on a frozen
//     frame, while the landing overlay covers the canvas.
//
// Command model (ambre-spec-commands.md): every trigger -- toolbar button,
// keyboard shortcut, context menu -- produces the SAME `StaticKey<Commands>` ->
// `LogicCommand`, targeting the currently routed document (`current_doc`).
//
// Compiles ONLY on wasm32 targets (depends on web_sys, wgpu, leptos), save
// the decisions of the switchboard (`relay`). The host builds those for
// their tests, with the few items they read.
// ============================================================================

#[cfg(target_arch = "wasm32")]
use ambre_chrome::commands::Keymap;
#[cfg(target_arch = "wasm32")]
use ambre_core::id::Sheet;
#[cfg(target_arch = "wasm32")]
use ambre_core::{Commands, StaticKey};
#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;

#[cfg(target_arch = "wasm32")]
use ambre_bus::conduit;
#[cfg(target_arch = "wasm32")]
use ambre_bus::{Embed, LogicEvent, MemberInfo, RestCommand, SyncCommand};
#[cfg(target_arch = "wasm32")]
use ambre_chrome::{
    AppShell, CanvasCell, CanvasOverlay, CommandStates, ContentBar, ContextMenu, ContextRegion,
    Dialog, FormulaBar, Header, Panel, Sidebar, StatusBar, ToastHost, Toasts, Toolbar,
};
#[cfg(target_arch = "wasm32")]
use ambre_core::id::{Document, Frame, Id, User};
#[cfg(target_arch = "wasm32")]
use ambre_core::{Board, Doc, PageLoad, Scale, View};
#[cfg(target_arch = "wasm32")]
use ambre_logic::app::{AppCommand, LogicCommand, UiEvent};
#[cfg(target_arch = "wasm32")]
use ambre_toile::message::{Broadcast, PresentMode, SlidePosition};
#[cfg(target_arch = "wasm32")]
use ambre_trame::message::SheetTab;
// Trame-specific chrome (command wiring + toolbar / selection-toolbar markup +
// status label). The launcher stays app-agnostic and reaches into this module
// for every Trame concern -- it names no command, button, or event variant itself.
#[cfg(target_arch = "wasm32")]
use ambre_toile::chrome as toile_chrome;
#[cfg(target_arch = "wasm32")]
use ambre_toile::ui::ToileView;
#[cfg(target_arch = "wasm32")]
use ambre_trame::chrome as trame_chrome;
#[cfg(target_arch = "wasm32")]
use ambre_trame::render::FormulaAction;
#[cfg(target_arch = "wasm32")]
use ambre_trame::ui::TrameView;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos_icons::Icon;
#[cfg(target_arch = "wasm32")]
use leptos_router::components::Router;
#[cfg(target_arch = "wasm32")]
use leptos_router::hooks::use_location;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

/// The account keys on the launcher: setup, recovery words, recovery.
#[cfg(target_arch = "wasm32")]
mod account;
/// The selection anchor, mirrored from the canvas into the chrome.
#[cfg(target_arch = "wasm32")]
mod anchor;
/// The avatar pictures the page asks for and drops, decided from its events.
#[cfg(any(target_arch = "wasm32", test))]
mod avatars;
/// The screens before the home: the sign-in panel, its passphrase and language.
#[cfg(target_arch = "wasm32")]
mod before_home;
/// The client of a call on the UI thread.
#[cfg(target_arch = "wasm32")]
mod call;
/// The devices of a call: the device list, the stored choice and the routing.
#[cfg(target_arch = "wasm32")]
mod call_devices;
/// The ring of the page: its alert, its tone and its timer.
#[cfg(target_arch = "wasm32")]
mod call_ring;
/// What the video region shows of the call: the participants, their videos and who speaks.
#[cfg(target_arch = "wasm32")]
mod call_stage;
/// The volumes of a call: the volume of each member, the gain and its meter.
#[cfg(target_arch = "wasm32")]
mod call_volumes;
/// The chrome of each document application, fed from the Logic thread.
#[cfg(target_arch = "wasm32")]
mod chrome_mirror;
/// The log subscriber, whose decisions the host tier tests.
#[cfg(any(target_arch = "wasm32", test))]
mod console_trace;
/// The create the launcher asked the Logic thread for.
#[cfg(target_arch = "wasm32")]
mod creating;
/// What the page holds of the deletion of the account.
#[cfg(target_arch = "wasm32")]
mod deletion;
/// The question before the user leaves a place, as a state.
#[cfg(any(target_arch = "wasm32", test))]
mod departure_form_state;
/// The development sign-in, behind the `dev-login` feature (`ZK-045`).
#[cfg(target_arch = "wasm32")]
mod dev_login;
/// The signed-in devices the settings list.
#[cfg(target_arch = "wasm32")]
mod devices;
/// The order, the groups and the search of the launcher's list.
#[cfg(any(target_arch = "wasm32", test))]
mod doc_list;
/// The gallery page of the visual system, behind `chrome-gallery`.
#[cfg(all(feature = "chrome-gallery", target_arch = "wasm32"))]
mod gallery;
/// The rows the message list holds, which a failed belt prints.
#[cfg(all(feature = "dev-login", target_arch = "wasm32"))]
mod held_rows;
/// The home screen once a session holds.
#[cfg(target_arch = "wasm32")]
mod home;
/// The frame driver: the closed registry of views and the host that runs one.
#[cfg(target_arch = "wasm32")]
mod host;
/// What the page takes of the keyboard while a document opens.
#[cfg(any(target_arch = "wasm32", test))]
mod input_gate;
/// The inviters earlier opens proved, which the route sends ahead of an open.
#[cfg(any(target_arch = "wasm32", test))]
mod kept;
/// The keys gate of the home screen: unlock or set up a provider account.
#[cfg(any(target_arch = "wasm32", test))]
mod keys_gate;
/// The landing page: the overlay shown on the `/` route.
#[cfg(target_arch = "wasm32")]
mod landing;
/// The limits of the instance as the client shows them.
#[cfg(any(target_arch = "wasm32", test))]
mod limits;
/// The local store the Main thread drives, within its budget (`RESID-002`).
#[cfg(target_arch = "wasm32")]
mod local_store;
/// The Murmure chrome, fed from the Logic thread's events.
#[cfg(target_arch = "wasm32")]
mod murmure_mirror;
/// The system notifications of an open tab.
#[cfg(target_arch = "wasm32")]
mod notify;
/// The launcher's one writer on the UI to Logic queue (`BUS-035`).
#[cfg(target_arch = "wasm32")]
mod outbox;
/// The dialog of the members of a document or of a space, as a state.
#[cfg(any(target_arch = "wasm32", test))]
mod people_form_state;
/// The link from the Logic thread to the local store.
#[cfg(target_arch = "wasm32")]
mod persist;
/// The push of a closed tab: the service worker and the subscription.
#[cfg(target_arch = "wasm32")]
mod push;
/// The URL routing: the pathname read as a route.
#[cfg(target_arch = "wasm32")]
mod route;
/// The route binding, polled each frame.
#[cfg(target_arch = "wasm32")]
mod route_binding;
/// What the page makes of the user settings, testable on the host.
#[cfg(any(target_arch = "wasm32", test))]
mod settings_view;
/// The provider sign-in on the UI thread.
#[cfg(target_arch = "wasm32")]
mod signin;
/// What the switchboard decides, testable on the host.
#[cfg(any(target_arch = "wasm32", test))]
mod switchboard;
/// The word one tab sends the others when its session ends.
#[cfg(target_arch = "wasm32")]
mod tab_signal;
/// The browser tab title, written when it changes.
#[cfg(target_arch = "wasm32")]
mod tab_title;
/// The recipient's key, compared and confirmed before a share.
#[cfg(any(target_arch = "wasm32", test))]
mod tofu;
/// The trash and the copies as this page follows them.
#[cfg(any(target_arch = "wasm32", test))]
mod trash;
/// The seal of the local store's rows, asked of the Sync worker.
#[cfg(target_arch = "wasm32")]
mod vault;
/// The version history of a document, as a state.
#[cfg(any(target_arch = "wasm32", test))]
mod version_history_form_state;

// The crate's unit tests (pure helpers in `route`/`host`) run under headless
// Chrome (`just test-wasm`). The recipe sets `WASM_BINDGEN_TEST_ONLY_WEB`, so
// the runner skips any test binary not configured for the browser -- declare
// it once here for the whole lib-test.
#[cfg(test)]
#[cfg(target_arch = "wasm32")]
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);
/// The page the wasm tests share, given back clean to each one.
#[cfg(test)]
#[cfg(target_arch = "wasm32")]
mod test_page;

#[cfg(target_arch = "wasm32")]
use host::{AppView, ClipboardPaste, DocSwitcher};

#[cfg(target_arch = "wasm32")]
use landing::{DocItem, LandingSignals};
#[cfg(target_arch = "wasm32")]
use tofu::TofuPrompt;

/// The bounds of the queues between the threads.
#[cfg(any(target_arch = "wasm32", test))]
mod queues;
/// The handle a reactive mount hands back to the imperative wiring.
#[cfg(target_arch = "wasm32")]
mod slot;

#[cfg(any(target_arch = "wasm32", test))]
use queues::CHANNEL_CAPACITY;
#[cfg(target_arch = "wasm32")]
use queues::SYNC_INBOX_MARKS;
#[cfg(target_arch = "wasm32")]
use slot::Slot;

/// The state the header shows: loading, and the link of the document.
#[cfg(any(target_arch = "wasm32", test))]
mod chrome_status;
/// The boot of the client, and the relay of its frame loop.
#[cfg(target_arch = "wasm32")]
mod launcher;
/// The signal holder of the shell, which the relay writes.
#[cfg(target_arch = "wasm32")]
mod wiring;

#[cfg(any(target_arch = "wasm32", test))]
use chrome_status::{CapHold, ChromeStatus, Hydration};
#[cfg(target_arch = "wasm32")]
pub use launcher::main;
#[cfg(target_arch = "wasm32")]
use wiring::Wiring;

// The launcher is split across sibling modules; `launcher`, `shell` and
// `platform` inherit the crate's imports (and `Wiring`/`ChromeStatus`) via
// `use super::*`.
/// The leaf platform helpers: dispatch, the Sync worker spawn, the browser reads.
#[cfg(target_arch = "wasm32")]
mod platform;
/// The Leptos shell: the reactive state and the root view.
#[cfg(target_arch = "wasm32")]
mod shell;

#[cfg(target_arch = "wasm32")]
use ambre_bus::{Authored, Instant};
#[cfg(target_arch = "wasm32")]
use platform::{
    SyncInbox, fetch_dev_mode, inject_theme, install_board_file_drop, install_canvas_context_menu,
    install_command_keys, open_file_picker, paste_from_clipboard, post_to_worker, relay_pressure,
    spawn_sync_worker, switch_theme,
};
#[cfg(target_arch = "wasm32")]
use shell::mount_shell;
