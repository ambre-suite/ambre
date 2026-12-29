// ambre-app/src/landing.rs
// ============================================================================
// Landing page (UI thread): the overlay shown on the `/` route.
//
// A plain Leptos DOM view, consistent with the chrome, which is also Leptos. It
// is rendered as a full-bleed overlay ON TOP of the persistent canvas. The canvas
// is never unmounted, only covered (and its rAF paused) while on the landing.
// Its faces are driven by the `username` signal and the keys gate:
//
//   - Signed out (`username == None`): a sign-in panel. In dev (`dev_mode`),
//     a username field that dispatches `DevLogin` directly to the already
//     running Logic thread. No page reload, and the Sync worker keeps its keys.
//     Only a build with the `dev-login` feature shows the field (`ZK-045`).
//     Otherwise an OIDC button. The panel carries the Ambre wordmark + tagline.
//   - Signed in with the provider, keys not open yet: the keys gate
//     (`keys_gate/view.rs`), an unlock or the setup of the keys. It stands before
//     both other faces while it shows.
//   - Signed in (`username == Some(..)`): the home (`home/screen.rs`), as
//     `research/mockups/launcher.html` draws it. Opening or creating a
//     document is a client pushState to `/trame/<id>`; the persistent canvas
//     swaps to it in place.
//
// Listing requires a session, so the signed-out panel gates access.
// ============================================================================

use ambre_bus::{DocType, RestCommand};
use ambre_chrome::Show;
use ambre_core::id::{Document, Id};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use ambre_chrome::Toasts;

use crate::route;

pub use crate::doc_list::DocItem;

/// How the server lets a user sign in, as `/api/auth/config` reports it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignInMode {
    /// Dev login: a bare username, no identity provider.
    Dev,
    /// The OIDC provider.
    Oidc,
}

impl SignInMode {
    /// The mode for the server's `dev_mode` flag.
    pub fn from_dev_flag(dev: bool) -> Self {
        if dev { Self::Dev } else { Self::Oidc }
    }

    pub fn is_dev(self) -> bool {
        self == Self::Dev
    }
}

/// Reactive handles the launcher fills as auth state and the document list
/// resolve. They are shared with the switchboard (session, document
/// list) and the config fetch (`dev_mode`).
#[derive(Clone, Copy)]
pub struct LandingSignals {
    /// Documents to list (only meaningful once signed in).
    pub docs: RwSignal<Vec<DocItem>>,
    /// Current user's display name once `SessionReady` arrives; `None` = signed out.
    pub username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// Whether the server enables dev login; `None` until `/api/auth/config` answers.
    pub dev_mode: RwSignal<Option<SignInMode>>,
    /// The app kind this page booted with (`lib.rs`, fixed per page load): drives
    /// the in-place-swap vs. hard-reload choice when opening/creating a document
    /// ([`route::needs_reload`]).
    pub booted: DocType,
    /// Where a refused `.ambre` file reaches the user (`DOCFILE-005`). The
    /// launcher raises no other notification, so this is the one handle it
    /// needs.
    pub toasts: Toasts,
    /// Where a plaintext `.ambre` container goes once read: the switchboard stores its payload sealed (`RESID-025`).
    pub opened_file: RwSignal<Option<crate::platform::OpenedFile>>,
    /// The face of the account keys, which covers the sign-in panel and the
    /// list while it is open (`ambre-spec-launcher.md` section 1.6).
    pub keys: crate::account::KeysSignals,
    /// The face a provider account shows before its list: an unlock or the
    /// setup of its keys (`CHROME-097`, `CHROME-098`).
    pub gate: crate::keys_gate::KeysGate,
    /// What the home reuses of the shell, and keeps for the session.
    pub home: crate::home::HomeWiring,
}

/// The landing overlay view. `to_logic` lets the dev sign-in panel dispatch
/// `DevLogin`, and the document cards dispatch rename/delete, to the live Logic
/// thread without a page reload.
pub fn landing_view(
    signals: LandingSignals,
    to_logic: crate::outbox::ShellOutbox,
) -> impl IntoView {
    let LandingSignals {
        docs,
        username,
        dev_mode,
        booted,
        toasts,
        opened_file,
        keys,
        gate,
        home,
    } = signals;

    // New document (`ambre-spec-launcher.md`): the app-agnostic type picker hands
    // us the chosen `DocType`. The Logic thread mints the id and stores the
    // first state, and the page opens the document once the store holds it
    // (`BUS-047`). The server row is created lazily on the first send, and no
    // name is asked (the clean default is unnamed). Same-kind creates swap in
    // place (keeping the Sync worker), a cross-kind create hard-reloads to
    // re-boot the right `AppView` -- both handled by
    // `open_document`/`route::needs_reload`.
    let on_pick = {
        let navigate = use_navigate();
        let creator = crate::creating::Creator {
            to_logic: to_logic.clone(),
            toasts,
            pending: home.state.creating,
        };
        Callback::new(move |doc_type: DocType| {
            let navigate = navigate.clone();
            crate::creating::ask(&creator, doc_type, move |doc_type, document_id| {
                open_document(&navigate, doc_type, document_id, booted);
            });
        })
    };

    // A sealed file waits here between the picker and the Sync worker
    // (`DOCFILE-014`). The bytes stay in this signal, not in the dialog: the
    // prompt owns the passphrase and nothing else, and the two only meet on
    // submission.
    let sealed_file = RwSignal::new(None::<ambre_core::Payload<ambre_core::SealedContainer>>);
    let passphrase_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let on_sealed = Callback::new(
        move |file: ambre_core::Payload<ambre_core::SealedContainer>| {
            sealed_file.set(Some(file));
            passphrase_open.set(ambre_chrome::Openness::Open);
        },
    );
    let on_passphrase = {
        let to_logic = to_logic.clone();
        Callback::new(
            move |passphrase: ambre_core::Confidential<ambre_core::Passphrase>| {
                let Some(sealed) = sealed_file.get_untracked() else {
                    return;
                };
                sealed_file.set(None);
                to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::OpenDocFile { sealed, passphrase },
                });
            },
        )
    };

    // Distinct clones for the two view sites (the `view!` macro's capture
    // analysis cannot share one binding across both closures).
    let to_logic_home = to_logic.clone();
    let to_logic_signin = to_logic.clone();
    let to_logic_keys = to_logic.clone();
    let to_logic_gate = to_logic.clone();
    // The gate stands before the list and the sign-in panel alike: a face
    // shown means the keys are still to open or to set up.
    let gated = move || gate.face.get().is_some();

    let open_file = Callback::new(move |()| {
        crate::platform::open_ambre_file_picker(toasts, on_sealed, opened_file);
    });

    view! {
        <div class="ambre-landing">
            // A provider account whose keys are still to open or to set up.
            // The setup and the recovery forms cover the gate.
            <Show when=move || keys.launcher() == crate::account::Launcher::Shown>
                {crate::keys_gate::keys_gate_view(gate, keys, to_logic_gate.clone())}
            </Show>

            // Signed in: the home. The recovery words show in a modal over it
            // (`CHROME-137`), and a reclaim of the address over its list
            // (`CHROME-146`).
            <Show when=move || username.get().is_some() && keys.launcher() == crate::account::Launcher::Shown && !gated()>
                {crate::home::home_view(
                    crate::home::HomeProps {
                        docs,
                        username,
                        booted,
                        toasts,
                        keys,
                        wiring: home,
                        open_file,
                        create: on_pick,
                    },
                    to_logic_home.clone(),
                )}
            </Show>

            // Signed out: the sign-in panel (dev field or OIDC button). In a
            // session on a development relay: the development panel, which
            // keeps the recovery link alone (`CHROME-135`).
            <Show when=move || {
                keys.launcher() == crate::account::Launcher::Shown
                    && !gated()
                    && (username.get().is_none() || dev_mode.get() == Some(SignInMode::Dev))
            }>
                {
                    let to_logic = to_logic_signin.clone();
                    move || crate::before_home::sign_in_panel(dev_mode, username, keys, gate.arrival, to_logic.clone())
                }
            </Show>

            // The setup or the recovery over both, or the words in a modal.
            {crate::account::keys_view(keys, to_logic_keys)}

            // The passphrase of a sealed file.
            <ambre_chrome::PassphraseDialog
                open=passphrase_open
                intent=ambre_chrome::PassphraseIntent::Open
                on_submit=on_passphrase
            />
        </div>
    }
}

/// Navigate to a document, choosing between an in-place router swap and a full page
/// reload (`ambre-spec-launcher.md`, CHROME-039). The booted `AppView` is fixed per
/// page load. A target whose render kind differs from the booted kind
/// (`route::needs_reload`) must hard-navigate (`location.set_href`) to re-boot the
/// right view. A same-kind target uses the router pushState `navigate`, which swaps
/// the document in place and keeps the Sync worker/session alive.
pub(crate) fn open_document(
    navigate: &impl Fn(&str, leptos_router::NavigateOptions),
    doc_type: DocType,
    document_id: Id<Document>,
    booted: DocType,
) {
    let path = route::doc_path(doc_type, document_id);
    if route::needs_reload(doc_type, booted) {
        if let Some(window) = web_sys::window() {
            crate::creating::leave_for(document_id);
            let _ = window.location().set_href(&path);
        }
    } else {
        navigate(&path, Default::default());
    }
}

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`, so the launcher chrome is only
// reachable on the wasm target. These mount the sign-in faces into a real
// headless Chrome document and drive them through `web-sys` (`just test-wasm`).
#[cfg(test)]
#[path = "landing_tests.rs"]
mod tests;
