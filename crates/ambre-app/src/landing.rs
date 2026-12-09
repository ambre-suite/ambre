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
//   - Signed in (`username == Some(..)`): the home (`home.rs`), as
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
                    move || sign_in_panel(dev_mode, username, keys, to_logic.clone())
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
            let _ = window.location().set_href(&path);
        }
    } else {
        navigate(&path, Default::default());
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

// -- Tests (wasm tier) -------------------------------------------------------
// The crate is `#![cfg(target_arch = "wasm32")]`, so the launcher chrome is only
// reachable on the wasm target. These mount the sign-in faces into a real
// headless Chrome document and drive them through `web-sys` (`just test-wasm`).
#[cfg(test)]
mod tests {
    use super::*;
    use leptos::mount::mount_to;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn document() -> web_sys::Document {
        web_sys::window().unwrap().document().unwrap()
    }

    /// Mount a view into its own container appended to the body, mirroring the
    /// Trame chrome tests. A per-test container keeps the runner's own harness
    /// DOM nodes untouched, and the test's owner keeps the view for assertions.
    fn mount_in_container<F, N>(f: F) -> web_sys::Element
    where
        F: FnOnce() -> N + 'static,
        N: IntoView + 'static,
    {
        let container = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&container).unwrap();
        let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
        // The mount lives as long as the owner of the test, and leaves with the
        // signals it reads. A forgotten mount kept effects that could run in the
        // next test and read disposed signals.
        StoredValue::new_local(mount_to(target, f));
        container
    }

    fn click(el: &web_sys::Element) {
        el.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
    }

    /// Yield to the event loop so leptos flushes the reactive DOM update a click
    /// scheduled. CSR render effects run on a microtask, not synchronously in the
    /// click handler.
    async fn tick() {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 0)
                .unwrap();
        });
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    }

    /// The provider control asks for the provider's address, and goes nowhere
    /// on its own: the page stays put until the address arrives (`CHROME-095`).
    #[wasm_bindgen_test]
    async fn the_provider_control_asks_for_the_address() {
        let owner = Owner::new();
        owner.set();
        let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let dev_mode = RwSignal::new(Some(SignInMode::Oidc));
        let before = web_sys::window().unwrap().location().href().unwrap();

        let container = mount_in_container(move || {
            sign_in_panel(
                dev_mode,
                RwSignal::new(None),
                crate::account::KeysSignals::new(),
                crate::outbox::ShellOutbox::new(tx),
            )
        });
        let button = container
            .query_selector(".ambre-signin-btn")
            .unwrap()
            .unwrap();
        click(&button);
        tick().await;

        let sent: Vec<LogicCommand> = rx.try_iter().collect();
        assert_eq!(sent.len(), 1);
        assert!(matches!(
            &sent[0],
            LogicCommand::Rest { cmd: RestCommand::ProviderSignIn { provider }, .. }
                if *provider == ambre_core::OidcProvider::Google
        ));
        assert_eq!(
            web_sys::window().unwrap().location().href().unwrap(),
            before
        );
        container.remove();
    }

    /// `CHROME-146`, `CHROME-147`: the launcher of a session names a reclaim of its
    /// address, then says that shares to the address now reach the verified
    /// account. The notice is an alert, and an account that holds its address
    /// shows none.
    #[wasm_bindgen_test]
    async fn the_launcher_names_a_reclaimed_address_and_what_it_means() {
        let owner = Owner::new();
        owner.set();
        let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let keys = crate::account::KeysSignals::new();
        let signals = LandingSignals {
            docs: RwSignal::new(Vec::new()),
            username: RwSignal::new(Some(
                ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
            )),
            dev_mode: RwSignal::new(Some(SignInMode::Oidc)),
            booted: DocType::Prose,
            toasts: Toasts::new(),
            opened_file: RwSignal::new(None),
            keys,
            gate: crate::keys_gate::KeysGate::new(),
            home: crate::home::HomeWiring::detached(),
        };
        let container = mount_in_container(move || {
            view! {
                <leptos_router::components::Router>
                    {landing_view(signals, crate::outbox::ShellOutbox::new(tx))}
                </leptos_router::components::Router>
            }
        });
        tick().await;
        let notice = |c: &web_sys::Element| {
            c.query_selector(".ambre-address-reclaimed[role='alert']")
                .unwrap()
        };
        assert!(
            notice(&container).is_none(),
            "an account that holds its address shows a reclaim"
        );
        assert!(
            container.query_selector(".ambre-home").unwrap().is_some(),
            "the launcher shows no session"
        );

        keys.address_reclaimed();
        tick().await;
        let shown = notice(&container).expect("the launcher names the reclaim");
        let title = shown
            .query_selector("h2")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap();
        assert_eq!(title, "Your address was reclaimed");
        let meaning = shown
            .query_selector("p")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap();
        assert!(
            meaning.contains("shared with the address now reach that account, not yours"),
            "the notice does not say where a share goes: {meaning}"
        );
        container.remove();
    }

    /// The sign-out control asks the live threads to end the session, once,
    /// and leaves the page where it is until the worker confirms
    /// (`CHROME-107`).
    #[wasm_bindgen_test]
    async fn the_sign_out_control_ends_the_session_once() {
        let owner = Owner::new();
        owner.set();
        let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let before = web_sys::window().unwrap().location().href().unwrap();

        let container =
            mount_in_container(move || sign_out_control(crate::outbox::ShellOutbox::new(tx)));
        let button = container
            .query_selector(".ambre-sign-out")
            .unwrap()
            .unwrap();
        click(&button);
        tick().await;
        click(&button);
        tick().await;

        let sent: Vec<LogicCommand> = rx.try_iter().collect();
        assert_eq!(sent.len(), 1, "one sign-out, however many clicks");
        assert!(matches!(
            &sent[0],
            LogicCommand::Rest {
                cmd: RestCommand::Logout,
                ..
            }
        ));
        assert!(button.has_attribute("disabled"));
        assert_eq!(
            web_sys::window().unwrap().location().href().unwrap(),
            before
        );
        container.remove();
    }

    /// The sign-in panel shows neither route until the server has answered
    /// which one applies (`CHROME-045`).
    #[wasm_bindgen_test]
    async fn the_sign_in_waits_for_the_answer() {
        let owner = Owner::new();
        owner.set();
        let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let dev_mode = RwSignal::new(None);
        let container = mount_in_container(move || {
            sign_in_panel(
                dev_mode,
                RwSignal::new(None),
                crate::account::KeysSignals::new(),
                crate::outbox::ShellOutbox::new(tx),
            )
        });
        let routes = |c: &web_sys::Element| {
            (
                c.query_selector(".ambre-signin-input").unwrap().is_some(),
                c.query_selector(".ambre-signin-btn").unwrap().is_some(),
            )
        };
        assert_eq!(
            routes(&container),
            (false, false),
            "no route before the answer"
        );
        assert!(
            container
                .query_selector(".ambre-signin-loading")
                .unwrap()
                .is_some()
        );

        dev_mode.set(Some(SignInMode::Dev));
        tick().await;
        // A build without the development sign-in shows no name field,
        // whatever the relay answers (`ZK-045`).
        let dev = cfg!(feature = "dev-login");
        assert_eq!(
            routes(&container),
            (dev, dev),
            "the dev route once answered"
        );
        container.remove();
    }

    /// A recovery re-seals the seed of a session, so the dev panel links to
    /// it only while a session holds. Signed out, the form fails as not
    /// signed in, so the panel offers no recovery (`CHROME-135`). In a
    /// session the panel keeps the link alone, with no sign-in field.
    #[wasm_bindgen_test]
    async fn the_recovery_link_shows_only_in_a_session() {
        let owner = Owner::new();
        owner.set();
        let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let username = RwSignal::new(None);
        let container = mount_in_container(move || {
            sign_in_panel(
                RwSignal::new(Some(SignInMode::Dev)),
                username,
                crate::account::KeysSignals::new(),
                crate::outbox::ShellOutbox::new(tx),
            )
        });
        let link =
            |c: &web_sys::Element| c.query_selector(".ambre-signin-recover").unwrap().is_some();
        // The name field exists only in a build with the development
        // sign-in (`ZK-045`).
        assert_eq!(
            container
                .query_selector(".ambre-signin-input")
                .unwrap()
                .is_some(),
            cfg!(feature = "dev-login"),
            "the sign-in field follows the development sign-in signed out"
        );
        assert!(
            container
                .query_selector(".ambre-signin-setup")
                .unwrap()
                .is_none(),
            "a link to an anonymous account setup"
        );
        assert!(!link(&container), "a recovery link signed out");

        username.set(Some(
            ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
        ));
        tick().await;
        assert!(link(&container), "no recovery link in a session");
        assert!(
            container
                .query_selector(".ambre-signin-input")
                .unwrap()
                .is_none(),
            "the sign-in field shows in a session"
        );
        container.remove();
    }

    /// Every creatable type maps to a path that round-trips back to a matching
    /// document route. So a picked type boots the right engine on the hard nav.
    #[wasm_bindgen_test]
    fn creatable_types_round_trip_through_doc_path() {
        for &doc_type in DocType::creatable() {
            let id = Id::<Document>::mint();
            let route = route::parse(&route::doc_path(doc_type, id));
            assert_eq!(route.doc(), Some((doc_type, id)));
        }
    }
}
