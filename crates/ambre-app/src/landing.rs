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
//     (`keys_gate.rs`), an unlock or the setup of the keys. It stands before
//     both other faces while it shows.
//   - Signed in (`username == Some(..)`): the user's document list plus a
//     "new document" action. Opening or creating a document is a client
//     pushState to `/trame/<id>`; the persistent canvas swaps to it in place.
//
// Document cards (`ambre-spec-launcher.md`) show the type icon and the DECRYPTED
// name (or a dimmed "Untitled" placeholder). They also show the relative
// last-modified time and a discreet shared badge (member count > 1). Per-card
// inline rename and delete (behind an irreversible-action confirmation
// `<dialog>`) wire the existing `RenameDocument` / `DeleteDocument` REST flow.
// Listing requires a session, so the signed-out panel gates access.
// ============================================================================

use ambre_bus::{DocType, RestCommand};
use ambre_core::id::{Document, Id};
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;

use ambre_chrome::{ComposedName, Toasts};

use crate::route;
use ambre_core::{Instant, UnixMs};

pub use crate::doc_list::DocItem;

/// A document card of the list and its delete dialog.
mod cards;

#[cfg(test)]
use ambre_core::Relayed;
#[cfg(test)]
use cards::card_name;
use cards::{DeleteConfirm, doc_card};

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
        let to_logic = to_logic.clone();
        Callback::new(move |doc_type: DocType| {
            let navigate = navigate.clone();
            crate::creating::ask(&to_logic, toasts, doc_type, move |doc_type, document_id| {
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

    // The irreversible delete (E2EE: no server-side trash). A card only names
    // its target here; `DeleteConfirm` renders the name and holds the dispatch
    // behind its confirming action (`CHROME-041`).
    let pending_delete = RwSignal::new(None::<(Id<Document>, ComposedName)>);

    // Distinct clones for the two view sites (the `view!` macro's capture
    // analysis cannot share one binding across both closures).
    let to_logic_cards = to_logic.clone();
    let to_logic_signin = to_logic.clone();
    let to_logic_signout = to_logic.clone();
    let to_logic_keys = to_logic.clone();
    let to_logic_gate = to_logic.clone();
    // The gate stands before the list and the sign-in panel alike: a face
    // shown means the keys are still to open or to set up.
    let gated = move || gate.face.get().is_some();

    let confirm_delete = {
        let to_logic = to_logic.clone();
        Callback::new(move |document_id: Id<Document>| {
            let sent = to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::DeleteDocument { document_id },
            });
            // Optimistic removal -- the relay also re-lists on `DocumentDeleted`.
            // A refused delete leaves the card, which the user can try again
            // (`BUS-018`).
            if sent.accepted() {
                docs.update(|v| v.retain(|d| d.document_id != document_id));
            }
        })
    };

    view! {
        <div class="ambre-landing">
            <header class="ambre-landing-header">
                <span class="title">"Ambre"</span>
                <Show when=move || username.get().is_some()>
                    <div class="ambre-landing-actions">
                        <span class="ambre-landing-user">
                            {move || username.get().map(ambre_core::Validated::into_string).unwrap_or_default()}
                        </span>
                        // The account settings: the passphrase change covers
                        // the launcher until it ends (`CHROME-145`).
                        <button
                            class="ambre-change-passphrase"
                            on:click=move |_| keys.open(crate::account::KeysFace::ChangePassphrase)
                        >
                            {ambre_chrome::commands::tr!("Change passphrase", "Changer la phrase de passe")}
                        </button>
                        {sign_out_control(to_logic_signout.clone())}
                        <NewDocPicker on_pick=on_pick />
                        <button
                            class="ambre-open-file"
                            title=ambre_chrome::commands::tr!("Open an .ambre file from this device", "Ouvrir un fichier .ambre de cet appareil")
                            on:click=move |_| crate::platform::open_ambre_file_picker(
                                toasts,
                                on_sealed,
                                opened_file,
                            )
                        >
                            {ambre_chrome::commands::tr!("Open a file", "Ouvrir un fichier")}
                        </button>
                    </div>
                </Show>
            </header>

            // A provider sign-in reclaimed the address of the account
            // (`CHROME-146`). The notice stays over the list for the session.
            <Show when=move || username.get().is_some()>
                {crate::account::reclaim_notice(keys)}
            </Show>

            // A provider account whose keys are still to open or to set up.
            // The setup and the recovery forms cover the gate.
            <Show when=move || keys.launcher() == crate::account::Launcher::Shown>
                {crate::keys_gate::keys_gate_view(gate, keys, to_logic_gate.clone())}
            </Show>

            // Signed in: the document list. The recovery words show in a
            // modal over it (`CHROME-137`).
            <Show when=move || username.get().is_some() && keys.launcher() == crate::account::Launcher::Shown && !gated()>
                {document_list(docs, to_logic_cards.clone(), pending_delete, booted, toasts)}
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
                    move || sign_in_panel(dev_mode, username, keys, to_logic.clone())
                }
            </Show>

            // The setup or the recovery over both, or the words in a modal.
            {crate::account::keys_view(keys, to_logic_keys)}

            <DeleteConfirm pending=pending_delete on_confirm=confirm_delete />

            // The passphrase of a sealed file.
            <ambre_chrome::PassphraseDialog
                open=passphrase_open
                intent=ambre_chrome::PassphraseIntent::Open
                on_submit=on_passphrase
            />
        </div>
    }
}

/// The search field above the list, then the list in its bands
/// (`ambre-spec-launcher.md` section 1.8).
///
/// The query lives on this thread alone. It filters the rows the list already
/// holds, and no keystroke reaches another thread (`CHROME-122`). The field
/// carries its own accessible name, and the count a search lists is announced
/// politely (`CHROME-123`).
fn document_list(
    docs: RwSignal<Vec<DocItem>>,
    to_logic: crate::outbox::ShellOutbox,
    pending_delete: RwSignal<Option<(Id<Document>, ComposedName)>>,
    booted: DocType,
    toasts: Toasts,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    // A plain derivation, not a memo. The list is a handful of rows, and a
    // memo costs more code in the first download than the arrangement costs
    // time. The bands read the clock when the list or the query changes, as
    // the relative time of a card does.
    let rows = move || {
        let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
        docs.with(|list| query.with(|q| crate::doc_list::arrange(list, q, now)))
    };
    let searching = move || query.with(|q| !q.trim().is_empty());
    // One polite status line says what the list holds. That is the
    // invitation of an empty list, the count a query lists, or the news that
    // the query answers nothing (`CHROME-123`, `CHROME-124`). It is empty,
    // and hidden, otherwise.
    let status = move || {
        if docs.with(Vec::is_empty) {
            return ambre_chrome::commands::tr!(
                "No documents yet. Create one above.",
                "Aucun document pour l'instant. Cr\u{e9}ez-en un ci-dessus."
            )
            .to_owned();
        }
        if !searching() {
            return String::new();
        }
        match rows().len() {
            0 => ambre_chrome::commands::tr!(
                "No document name contains this search.",
                "Aucun nom de document ne contient cette recherche."
            )
            .to_owned(),
            1 => "1 document".to_owned(),
            n => format!("{n} documents"),
        }
    };
    view! {
        <div class="ambre-doc-search" role="search">
            <input
                type="search"
                class="ambre-doc-search-input"
                aria-label=ambre_chrome::commands::tr!("Search documents by name", "Rechercher des documents par nom")
                placeholder=ambre_chrome::commands::tr!("Search documents", "Rechercher des documents")
                on:input=move |e| query.set(event_target_value(&e))
                on:keydown=move |e| {
                    // Escape empties the query and keeps the focus in the
                    // field (`CHROME-125`).
                    if e.key() == "Escape" {
                        event_target::<web_sys::HtmlInputElement>(&e).set_value("");
                        query.set(String::new());
                    }
                }
            />
        </div>
        // `status` implies a polite live region, so it carries no `aria-live`.
        <p class="ambre-doc-empty" role="status">{status}</p>
        // One flat list: a band's heading rides on its first row, so the
        // cards keep one `<For>` and one `<ul>`.
        <ul class="ambre-doc-list">
            <For
                each=rows
                key=|row| (row.doc.document_id, row.doc.name.clone(), row.doc.updated_at, row.opens)
                children=move |row: crate::doc_list::Row| {
                    let heading = row.opens.map(|band| {
                        view! {
                            <li>
                                <h2 class="ambre-doc-group-heading">{band.heading()}</h2>
                            </li>
                        }
                    });
                    (heading, doc_card(row.doc, docs, to_logic.clone(), pending_delete, booted, toasts))
                }
            />
        </ul>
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
            let _ = window.location().set_href(&path);
        }
    } else {
        navigate(&path, Default::default());
    }
}

/// The "new document" type picker (`ambre-spec-launcher.md`, CHROME-038). A single header
/// control that, when opened, offers one entry per launcher-creatable `DocType`
/// ([`DocType::creatable`]), each labelled with its icon monogram + generic type
/// label ([`DocType::generic_label`]). Picking an entry runs `on_pick` with the
/// chosen type and closes the menu.
///
/// App-agnostic by construction: it iterates `DocType::creatable()` and never
/// names a single type, so a new creatable engine appears here automatically.
#[component]
pub fn NewDocPicker(
    /// Invoked with the chosen document type when the user picks an entry.
    on_pick: Callback<DocType>,
) -> impl IntoView {
    // Whether the type menu is expanded. A picked entry (or a re-click on the
    // button) collapses it.
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let menu_ref = NodeRef::<leptos::html::Ul>::new();
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            ambre_chrome::focus_first_item(&menu);
        }
    });

    view! {
        <div class="ambre-new-doc-picker">
            <button
                class="ambre-new-doc"
                aria-haspopup="menu"
                aria-expanded=move || open.get().aria()
                on:click=move |_| open.update(|o| *o = o.toggled())
            >
                {ambre_chrome::commands::tr!("New document", "Nouveau document")}
            </button>
            <Show when=move || open.get() == ambre_chrome::Openness::Open>
                <ul
                    class="ambre-new-doc-menu"
                    role="menu"
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(menu) = menu_ref.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &menu, || open.set(ambre_chrome::Openness::Closed));
                        }
                    }
                >
                    {DocType::creatable()
                        .iter()
                        .map(|&doc_type| {
                            view! {
                                <li
                                    class="ambre-new-doc-option"
                                    role="menuitem"
                                    tabindex="-1"
                                    aria-label=doc_type.generic_label()
                                    on:click=move |_| {
                                        open.set(ambre_chrome::Openness::Closed);
                                        on_pick.run(doc_type);
                                    }
                                >
                                    <span aria-hidden="true" class=format!(
                                        "ambre-doc-icon ambre-doc-icon-{}",
                                        doc_type.name().to_lowercase(),
                                    )>{doc_type.icon()}</span>
                                    <span class="ambre-new-doc-option-label">
                                        {doc_type.generic_label()}
                                    </span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </Show>
        </div>
    }
}

/// The signed-out sign-in panel. Renders a dev-login field when the server
/// reports `dev_mode`, an OIDC button otherwise, and a neutral placeholder
/// until `/api/auth/config` has answered.
/// The sign-out control (`CHROME-107`). It asks the live threads to end the
/// session, once: the page boots home afresh when the Sync worker confirms,
/// so nothing here clears anything.
pub(crate) fn sign_out_control(to_logic: crate::outbox::ShellOutbox) -> impl IntoView {
    let leaving = RwSignal::new(false);
    view! {
        <button
            class="ambre-sign-out"
            disabled=move || leaving.get()
            on:click=move |_| {
                if leaving.get_untracked() {
                    return;
                }
                // A refused sign-out leaves the button live (`BUS-018`).
                let sent = to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::Logout,
                });
                if sent.accepted() {
                    leaving.set(true);
                }
            }
        >
            {move || if leaving.get() { ambre_chrome::commands::tr!("Signing out...", "D\u{e9}connexion...") } else { ambre_chrome::commands::tr!("Sign out", "Se d\u{e9}connecter") }}
        </button>
    }
}

fn sign_in_panel(
    dev_mode: RwSignal<Option<SignInMode>>,
    username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    keys: crate::account::KeysSignals,
    to_logic: crate::outbox::ShellOutbox,
) -> impl IntoView {
    move || {
        match dev_mode.get() {
        // In a session, the development panel keeps only the recovery: a
        // recovery re-seals the seed of that session (`CHROME-135`). The
        // sign-in field stays hidden, so the setup ends in the list alone
        // (`CHROME-132`).
        Some(SignInMode::Dev) if username.get().is_some() => view! {
            <div class="ambre-dev-panel">
                <button
                    class="ambre-signin-link ambre-signin-recover"
                    on:click=move |_| keys.open(crate::account::KeysFace::Recover)
                >
                    {ambre_chrome::commands::tr!("Recover an account with its recovery words", "R\u{e9}cup\u{e9}rer un compte avec ses mots de r\u{e9}cup\u{e9}ration")}
                </button>
            </div>
        }
        .into_any(),
        None => view! {
            <div class="ambre-signin">
                <p class="ambre-signin-loading">"Connecting..."</p>
            </div>
        }
        .into_any(),
        Some(SignInMode::Dev) => {
            // Dev login: the name field, in a build that holds it alone
            // (`ZK-045`). The user (and derived keys) are created server-side
            // on the fly; the session reply flips `username`, revealing the
            // document list.
            view! {
                <div class="ambre-signin">
                    <span class="ambre-signin-wordmark">"Ambre"</span>
                    <p class="ambre-signin-tagline">
                        {ambre_chrome::commands::tr!("Private collaborative office suite. End-to-end encrypted.", "Suite bureautique collaborative et priv\u{e9}e. Chiffr\u{e9}e de bout en bout.")}
                    </p>
                    {crate::dev_login::sign_in_field(to_logic.clone())}
                    // No setup link: no anonymous account exists (`SRV-319`).
                    // No recovery link: signed out, the form fails as not
                    // signed in (`CHROME-135`).
                </div>
            }
            .into_any()
        }
        Some(SignInMode::Oidc) => {
            // Ask the Sync worker for the provider's address; the reply sends
            // the browser there (`CHROME-095`). The page itself requests nothing.
            let to_logic = to_logic.clone();
            let provider = crate::signin::offered_provider();
            view! {
                <div class="ambre-signin">
                    <span class="ambre-signin-wordmark">"Ambre"</span>
                    <p class="ambre-signin-tagline">
                        {ambre_chrome::commands::tr!("Private collaborative office suite. End-to-end encrypted.", "Suite bureautique collaborative et priv\u{e9}e. Chiffr\u{e9}e de bout en bout.")}
                    </p>
                    <button
                        class="ambre-signin-btn"
                        on:click=move |_| {
                            to_logic.send(LogicCommand::Rest {
                                id: ambre_bus::next_request(),
                                cmd: RestCommand::ProviderSignIn { provider },
                            });
                        }
                    >
                        {match provider {
                            ambre_core::OidcProvider::Google => ambre_chrome::commands::tr!("Sign in with Google", "Se connecter avec Google"),
                            ambre_core::OidcProvider::Oidc => ambre_chrome::commands::tr!("Sign in with your organization", "Se connecter avec votre organisation"),
                        }}
                    </button>
                </div>
            }
            .into_any()
        }
    }
    }
}

/// The wasm-tier tests of the landing page.
#[cfg(test)]
#[path = "landing_tests.rs"]
mod tests;
