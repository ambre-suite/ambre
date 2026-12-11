// ambre-app/src/home.rs
// ============================================================================
// The home screen once a session holds (`ambre-spec-launcher.md` section 2,
// the home, part by part). `research/mockups/launcher.html` draws it. It holds
// the header of the shell, the navigation, the creation row and the list. A
// phone adds a tab bar on the bottom edge. One tree serves both widths: the
// stylesheet lays it out.
//
// The page arranges the rows the Sync thread already decrypted, and nothing
// else (`CHROME-122`). The pure rules live in `doc_list.rs`, which the host
// tier tests. This file binds them to the DOM.
// ============================================================================

use ambre_bus::{DocType, MemberInfo, RestCommand, Role};
use ambre_chrome::{ComposedName, Openness, Show, Toasts};
use ambre_core::Flag as _;
use ambre_core::id::{Document, Id, Space, User};
use ambre_core::{Instant, LinkState, Relayed, Sec, UnixMs, Validated};
use ambre_logic::app::LogicCommand;
use ambre_murmure::chrome::MurmureRelay;
use leptos::prelude::*;
use leptos_icons::Icon;
use leptos_router::hooks::use_navigate;
use std::collections::HashSet;
use wasm_bindgen::JsCast;

use crate::doc_list::{self, DocItem, ListView, Owners, Recency, RowAction};
use crate::outbox::ShellOutbox;

/// Whether the first listing of the session arrived (`CHROME-520`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Listing {
    /// No listing yet: the list shows placeholder rows.
    #[default]
    Waiting,
    /// The relay answered once.
    Arrived,
    /// The listing failed before any arrived: the list shows the failure and
    /// Retry (`CHROME-587`).
    Failed(ambre_core::ApiFailure),
}

impl Listing {
    /// The listing once a request for it fails with `failure`. A list that
    /// arrived once stays (`CHROME-587`).
    pub(crate) const fn failed(self, failure: ambre_core::ApiFailure) -> Self {
        match self {
            Self::Arrived => Self::Arrived,
            Self::Waiting | Self::Failed(_) => Self::Failed(failure),
        }
    }
}

/// What the home keeps for the whole session, beside the list. It holds
/// whether the listing arrived and the names of the owners already asked. It
/// also holds the link of the session and the copies this device holds.
#[derive(Clone, Copy)]
pub(crate) struct HomeState {
    pub(crate) listed: RwSignal<Listing>,
    pub(crate) owners: RwSignal<Owners>,
    /// The link of the session to the relay, `None` until the Sync worker
    /// reports one (`CHROME-528`).
    pub(crate) relay: RwSignal<Option<LinkState>>,
    /// The documents whose copy the local store holds (`CHROME-529`).
    pub(crate) copies: RwSignal<HashSet<Id<Document>>>,
    /// The words that name each entry the last listing dropped, `None` when
    /// it dropped none (`CHROME-588`).
    pub(crate) unreadable: RwSignal<Option<String>>,
    /// The limits of the instance the last listing carried (`SRV-377`).
    pub(crate) limits: RwSignal<ambre_bus::InstanceLimits>,
    /// The document whose open failed under a retention, which the card of
    /// an expired document names (`CHROME-486`, `CHROME-487`).
    pub(crate) gone: RwSignal<Option<Id<Document>>>,
}

impl HomeState {
    pub(crate) fn new() -> Self {
        Self {
            listed: RwSignal::new(Listing::Waiting),
            owners: RwSignal::new(Owners::default()),
            relay: RwSignal::new(None),
            copies: RwSignal::new(HashSet::new()),
            unreadable: RwSignal::new(None),
            limits: RwSignal::new(ambre_bus::InstanceLimits::default()),
            gone: RwSignal::new(None),
        }
    }
}

/// The handles of the shell the home reuses: the Murmure chrome, the two
/// header menus and their dialogs.
#[derive(Clone, Copy)]
pub(crate) struct HomeWiring {
    pub(crate) state: HomeState,
    /// The spaces of the user and their marks (`CHROME-524`, `CHROME-541`).
    pub(crate) murmure: MurmureRelay,
    pub(crate) me: RwSignal<Option<Id<User>>>,
    /// The member lists the relay answered last, which name the address of
    /// the user in the avatar menu.
    pub(crate) members: RwSignal<Vec<MemberInfo>>,
    pub(crate) theme: RwSignal<ambre_canvas::Theme>,
    /// Switches the theme, as the avatar menu of an application does.
    pub(crate) on_theme: Callback<()>,
    pub(crate) settings_open: RwSignal<Openness>,
    pub(crate) about_open: RwSignal<Openness>,
    /// The commands of the booted application, which Keyboard shortcuts
    /// lists.
    pub(crate) table: &'static [ambre_chrome::commands::Command],
}

/// The place the navigation or the tab bar shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Place {
    Documents,
    Shared,
    /// The spaces of Murmure, a tab of the phone alone.
    Murmure,
}

impl Place {
    fn view(self) -> ListView {
        match self {
            Self::Shared => ListView::SharedWithMe,
            Self::Documents | Self::Murmure => ListView::Every,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Documents => ambre_chrome::commands::tr!("Documents", "Documents"),
            Self::Shared => ambre_chrome::commands::tr!("Shared with me", "Partag\u{e9}s avec moi"),
            Self::Murmure => "Murmure",
        }
    }
}

/// Whether the browser reports a network. The home shows the offline state
/// while it reports none (`CHROME-577`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Network {
    Down,
    Up,
}

impl Network {
    fn now() -> Self {
        let up = web_sys::window().is_none_or(|w| w.navigator().on_line());
        if up { Self::Up } else { Self::Down }
    }
}

/// Everything a row reads and writes, shared by every row of the list.
#[derive(Clone, Copy)]
struct Rows {
    docs: RwSignal<Vec<DocItem>>,
    query: RwSignal<String>,
    place: RwSignal<Place>,
    network: RwSignal<Network>,
    /// The link of the session to the relay (`CHROME-528`).
    relay: RwSignal<Option<LinkState>>,
    /// The documents whose copy this device holds (`CHROME-529`).
    copies: RwSignal<HashSet<Id<Document>>>,
    /// The limits of the instance the last listing carried (`SRV-377`).
    limits: RwSignal<ambre_bus::InstanceLimits>,
    owners: RwSignal<Owners>,
    /// The row whose menu is open.
    menu_for: RwSignal<Option<Id<Document>>>,
    /// The row whose name is a field.
    renaming: RwSignal<Option<Id<Document>>>,
    pending_delete: RwSignal<Option<(Id<Document>, ComposedName)>>,
    /// The row a member asked to leave, waiting for the confirmation.
    pending_leave: RwSignal<Option<(Id<Document>, ComposedName)>>,
    booted: DocType,
    toasts: Toasts,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
}

/// Whether a row opens while the home shows the offline state
/// (`CHROME-529`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reach {
    /// The link is up, or this device holds a copy of the document.
    Opens,
    /// The home is offline, and this device holds no copy of the document.
    NeedsNetwork,
}

impl Rows {
    /// The network the home shows: down when the browser reports none
    /// (`CHROME-577`), or when the link of the session is down
    /// (`CHROME-528`). Before the first report of the link, the browser
    /// alone decides, so a boot shows no offline state it would take back.
    fn link(self) -> Network {
        if self.network.get() == Network::Down || self.relay.get() == Some(LinkState::Disconnected)
        {
            Network::Down
        } else {
            Network::Up
        }
    }

    /// Whether the row of `id` opens: it needs the network while the home is
    /// offline and this device holds no copy of its document (`CHROME-529`).
    fn reach(self, id: Id<Document>) -> Reach {
        if self.link() == Network::Down && !self.copies.with(|held| held.contains(&id)) {
            Reach::NeedsNetwork
        } else {
            Reach::Opens
        }
    }
}

/// What the overlay hands the home.
pub(crate) struct HomeProps {
    pub(crate) docs: RwSignal<Vec<DocItem>>,
    pub(crate) username: RwSignal<Option<Validated<ambre_core::DisplayName>>>,
    pub(crate) booted: DocType,
    pub(crate) toasts: Toasts,
    pub(crate) keys: crate::account::KeysSignals,
    pub(crate) wiring: HomeWiring,
    /// Picks a file and opens what it carries.
    pub(crate) open_file: Callback<()>,
    /// Creates a document of a kind and opens it.
    pub(crate) create: Callback<DocType>,
}

/// The home: the header, the navigation, the creation row and the list.
pub(crate) fn home_view(props: HomeProps, to_logic: ShellOutbox) -> impl IntoView {
    let HomeProps {
        docs,
        username,
        booted,
        toasts,
        keys,
        wiring,
        open_file,
        create,
    } = props;
    let query = RwSignal::new(String::new());
    let place = RwSignal::new(Place::Documents);
    let network = RwSignal::new(Network::now());
    for (event, state) in [("online", Network::Up), ("offline", Network::Down)] {
        let handle = window_event_listener_untyped(event, move |_| network.set(state));
        on_cleanup(move || handle.remove());
    }
    let rows = Rows {
        docs,
        query,
        place,
        network,
        relay: wiring.state.relay,
        copies: wiring.state.copies,
        limits: wiring.state.limits,
        owners: wiring.state.owners,
        menu_for: RwSignal::new(None),
        renaming: RwSignal::new(None),
        pending_delete: RwSignal::new(None),
        pending_leave: RwSignal::new(None),
        booted,
        toasts,
        to_logic: StoredValue::new_local(to_logic.clone()),
    };
    // The owners of the list are asked once each in the session
    // (`CHROME-539`): one member list per owner names them.
    {
        let to_logic = to_logic.clone();
        Effect::new(move |_| {
            let asked = docs.with(|list| wiring.state.owners.try_update(|o| o.ask_next(list)));
            for document_id in asked.unwrap_or_default() {
                to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::ListDocumentMembers { document_id },
                });
            }
        });
    }
    let search_ref = NodeRef::<leptos::html::Input>::new();
    // `Ctrl+K` moves the focus to the search field (`CHROME-509`).
    let chord = window_event_listener(leptos::ev::keydown, move |ev| {
        if ambre_chrome::keybinding_from_event(&ev)
            == Some(ambre_chrome::commands::shared::PALETTE_CHORD)
            && let Some(field) = search_ref.get_untracked()
        {
            ev.prevent_default();
            let _ = field.focus();
        }
    });
    on_cleanup(move || chord.remove());
    let searching = RwSignal::new(Openness::Closed);
    // A phone shows the field once the search opens, then takes the keys to it.
    Effect::new(move |_| {
        if searching.get() == Openness::Open
            && let Some(field) = search_ref.get()
        {
            let _ = field.focus();
        }
    });
    let sheet = RwSignal::new(Openness::Closed);
    let shortcuts_open = RwSignal::new(Openness::Closed);
    let confirm_delete = {
        let to_logic = to_logic.clone();
        Callback::new(move |document_id: Id<Document>| {
            let sent = to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::DeleteDocument { document_id },
            });
            // Optimistic removal; the relay re-lists on `DocumentDeleted`. A
            // refused delete leaves the row (`BUS-018`).
            if sent.accepted() {
                docs.update(|v| v.retain(|d| d.document_id != document_id));
            }
        })
    };
    // The Sync worker signs the departure into the membership log, then
    // answers `DocumentLeft`, which drops the row (`CHROME-540`). Nothing is
    // removed before: a refused departure leaves the member in.
    let confirm_leave = {
        let to_logic = to_logic.clone();
        Callback::new(move |document_id: Id<Document>| {
            let _ = to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::LeaveDocument { document_id },
            });
        })
    };
    let sign_out = {
        let to_logic = to_logic.clone();
        Callback::new(move |()| {
            let _ = to_logic.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::Logout,
            });
        })
    };
    let passphrase = Callback::new(move |()| keys.open(crate::account::KeysFace::ChangePassphrase));
    let account = crate::shell::AccountWiring {
        username,
        me: wiring.me,
        members: wiring.members,
        theme: wiring.theme,
        on_theme: wiring.on_theme,
        settings_open: wiring.settings_open,
        on_sign_out: sign_out,
    };
    view! {
        <div
            class="ambre-home"
            data-place=move || match place.get() { Place::Documents => "documents", Place::Shared => "shared", Place::Murmure => "murmure" }
            data-searching=move || searching.get().aria()
        >
            <header class="ambre-home-top">
                // A phone gives its header to the search while it is open.
                <Show when=move || searching.get() == Openness::Closed>
                    {ambre_menu(create, open_file, wiring.about_open, shortcuts_open)}
                    <span class="ambre-home-title">{move || place.get().title()}</span>
                </Show>
                <label class="ambre-home-search" role="search">
                    <button
                        class="ambre-home-search-back"
                        aria-label=ambre_chrome::commands::tr!("Close the search", "Fermer la recherche")
                        on:click=move |_| {
                            query.set(String::new());
                            searching.set(Openness::Closed);
                        }
                    >
                        <Icon icon=icondata::LuArrowLeft />
                    </button>
                    <Icon icon=icondata::LuSearch />
                    <input
                        type="search"
                        class="ambre-home-search-input"
                        node_ref=search_ref
                        aria-label=ambre_chrome::commands::tr!("Search documents", "Rechercher des documents")
                        placeholder=ambre_chrome::commands::tr!("Search documents", "Rechercher des documents")
                        autocomplete="off"
                        prop:value=move || query.get()
                        on:input=move |e| query.set(event_target_value(&e))
                        on:keydown=move |e| {
                            // Escape empties the query and keeps the focus in
                            // the field (`CHROME-125`).
                            if e.key() == "Escape" {
                                query.set(String::new());
                            }
                        }
                    />
                    <Show
                        when=move || query.with(|q| !q.is_empty())
                        fallback=|| view! { <ambre_chrome::Kbd binding=ambre_chrome::commands::shared::PALETTE_CHORD /> }
                    >
                        <button
                            class="ambre-home-search-clear"
                            aria-label=ambre_chrome::commands::tr!("Clear the search", "Effacer la recherche")
                            on:click=move |_| query.set(String::new())
                        >
                            <Icon icon=icondata::LuX />
                        </button>
                    </Show>
                </label>
                <Show when=move || searching.get() == Openness::Closed>
                <div class="ambre-home-end">
                    <Show when=move || rows.link() == Network::Down>
                        <span
                            class="ambre-sync ambre-home-offline"
                            title=ambre_chrome::commands::tr!(
                                "The link to the relay is down. The list is the one this device last received.",
                                "Le lien avec le relais est coup\u{e9}. La liste est la derni\u{e8}re que cet appareil a re\u{e7}ue."
                            )
                        >
                            <span class="dot offline"></span>
                            <span class="label">{ambre_chrome::commands::tr!("Offline", "Hors ligne")}</span>
                        </span>
                    </Show>
                    <button
                        class="ambre-home-search-open"
                        aria-label=ambre_chrome::commands::tr!("Search documents", "Rechercher des documents")
                        on:click=move |_| searching.set(Openness::Open)
                    >
                        <Icon icon=icondata::LuSearch />
                    </button>
                    <crate::shell::AccountMenu account=account passphrase=Some(passphrase) />
                </div>
                </Show>
            </header>
            <div class="ambre-home-body">
                {navigation(rows, wiring.murmure, docs)}
                <main class="ambre-home-main" aria-label=move || place.get().title()>
                    {crate::account::reclaim_notice(keys)}
                    {move || wiring.state.unreadable.with(unreadable_notice)}
                    {main_column(rows, wiring, create, open_file)}
                </main>
            </div>
            <Show when=move || place.get() != Place::Murmure && query.with(String::is_empty)>
                <button
                    class="ambre-home-fab"
                    aria-label=ambre_chrome::commands::tr!("New", "Nouveau")
                    aria-haspopup="dialog"
                    on:click=move |_| sheet.set(Openness::Open)
                >
                    <Icon icon=icondata::LuPlus />
                </button>
            </Show>
            <nav class="ambre-home-tabbar" aria-label=ambre_chrome::commands::tr!("Places", "Lieux")>
                {[Place::Documents, Place::Shared, Place::Murmure]
                    .into_iter()
                    .map(|tab| {
                        let (icon, label) = match tab {
                            Place::Documents => (icondata::LuFileText, Place::Documents.title()),
                            Place::Shared => (icondata::LuUsers, ambre_chrome::commands::tr!("Shared", "Partag\u{e9}s")),
                            Place::Murmure => (icondata::LuMessagesSquare, "Murmure"),
                        };
                        view! {
                            <button
                                aria-current=move || (place.get() == tab).then_some("page")
                                on:click=move |_| place.set(tab)
                            >
                                <Icon icon=icon />
                                <span>{label}</span>
                            </button>
                        }
                    })
                    .collect_view()}
            </nav>
            <ambre_chrome::Dialog
                open=sheet
                class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-home-sheet")}
                label=ambre_chrome::commands::tr!("New", "Nouveau")
            >
                    <div class="ambre-home-sheet-head">
                        <b>{ambre_chrome::commands::tr!("New", "Nouveau")}</b>
                        <button
                            aria-label=ambre_chrome::commands::tr!("Close", "Fermer")
                            on:click=move |_| sheet.set(Openness::Closed)
                        >
                            <Icon icon=icondata::LuX />
                        </button>
                    </div>
                    {DocType::creatable()
                        .iter()
                        .map(|&kind| view! {
                            <button
                                class="ambre-home-sheet-kind"
                                data-kind=kind.as_str()
                                on:click=move |_| {
                                    sheet.set(Openness::Closed);
                                    create.run(kind);
                                }
                            >
                                {tile(kind)}
                                <span>{new_label(kind)}<small>{kind.name()}</small></span>
                            </button>
                        })
                        .collect_view()}
                    <hr />
                    <button
                        class="ambre-home-sheet-file"
                        on:click=move |_| {
                            sheet.set(Openness::Closed);
                            open_file.run(());
                        }
                    >
                        <Icon icon=icondata::LuFileUp />
                        {open_file_label()}
                    </button>
            </ambre_chrome::Dialog>
            <DeleteConfirm pending=rows.pending_delete on_confirm=confirm_delete />
            <LeaveConfirm pending=rows.pending_leave on_confirm=confirm_leave />
            <crate::shell::ShortcutsDialog open=shortcuts_open table=wiring.table />
        </div>
    }
}

/// The words of the control that opens a file.
fn open_file_label() -> &'static str {
    ambre_chrome::commands::tr!("Open a file...", "Ouvrir un fichier...")
}

/// The words of the control that creates a document of `kind`.
fn new_label(kind: DocType) -> String {
    ambre_chrome::commands::trf!(
        "New {}",
        "Nouveau : {}",
        kind.generic_label().to_lowercase()
    )
}

/// The line that says what a kind makes, on the first launch (`CHROME-519`).
fn purpose(kind: DocType) -> &'static str {
    match kind {
        DocType::Prose => ambre_chrome::commands::tr!(
            "Write a text, alone or together, with comments and suggestions.",
            "\u{c9}crire un texte, seul ou \u{e0} plusieurs, avec commentaires et suggestions."
        ),
        DocType::Trame => ambre_chrome::commands::tr!(
            "Calculate in a sheet, with formulas, filters and charts.",
            "Calculer dans une feuille, avec formules, filtres et graphiques."
        ),
        DocType::Toile => ambre_chrome::commands::tr!(
            "Draw on an infinite board, then present it as slides.",
            "Dessiner sur un tableau infini, puis le pr\u{e9}senter en diapositives."
        ),
        DocType::Murmure | DocType::Settings => "",
    }
}

/// The tile of a kind: its monogram on a tint of its own hue. The stylesheet
/// gives no kind the accent (`CHROME-537`).
fn tile(kind: DocType) -> impl IntoView {
    view! { <span class="ambre-home-tile" data-kind=kind.as_str() aria-hidden="true">{kind.icon()}</span> }
}

/// The Ambre menu of the home: Ambre home, New document, Open a file...,
/// Keyboard shortcuts and Help, in that order (`CHROME-508`).
fn ambre_menu(
    create: Callback<DocType>,
    open_file: Callback<()>,
    about_open: RwSignal<Openness>,
    shortcuts_open: RwSignal<Openness>,
) -> impl IntoView {
    let kinds = RwSignal::new(Openness::Closed);
    view! {
        <ambre_chrome::HeaderMenu
            label=ambre_chrome::commands::tr!("Ambre menu", "Menu Ambre")
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-brand")}
            trigger=move || view! {
                <span class="ambre-mark" aria-hidden="true"></span>
                <span class="ambre-brand-name">"Ambre"</span>
                <Icon icon=icondata::LuChevronDown />
            }
        >
            <button role="menuitem" class="ambre-menu-item ambre-home-entry" aria-current="page">
                <Icon icon=icondata::LuHouse />
                <span>{ambre_chrome::commands::tr!("Ambre home", "Accueil Ambre")}</span>
            </button>
            <div class="ambre-menu-sub">
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-new"
                    aria-haspopup="menu"
                    aria-expanded=move || kinds.get().aria()
                    on:click=move |ev| {
                        // The submenu opens inside the menu, which closes on
                        // any click.
                        ev.stop_propagation();
                        kinds.update(|k| *k = k.toggled());
                    }
                >
                    <Icon icon=icondata::LuPlus />
                    <span>{ambre_chrome::commands::tr!("New document", "Nouveau document")}</span>
                    <Icon icon=icondata::LuChevronRight />
                </button>
                <Show when=move || kinds.get() == Openness::Open>
                    <div class="ambre-submenu ambre-new-menu" role="group">
                        {DocType::creatable()
                            .iter()
                            .map(|&kind| view! {
                                <button
                                    role="menuitem"
                                    class="ambre-menu-item ambre-new-row"
                                    data-kind=kind.name()
                                    on:click=move |_| create.run(kind)
                                >
                                    {tile(kind)}
                                    <span>{kind.generic_label()}</span>
                                    <span class="ambre-menu-value">{kind.name()}</span>
                                </button>
                            })
                            .collect_view()}
                    </div>
                </Show>
            </div>
            <button role="menuitem" class="ambre-menu-item ambre-menu-import" on:click=move |_| open_file.run(())>
                <Icon icon=icondata::LuFileUp />
                <span>{open_file_label()}</span>
            </button>
            <hr class="ambre-menu-sep" />
            <button
                role="menuitem"
                class="ambre-menu-item ambre-menu-shortcuts"
                aria-haspopup="dialog"
                on:click=move |_| shortcuts_open.set(Openness::Open)
            >
                <Icon icon=icondata::LuKeyboard />
                <span>{ambre_chrome::commands::tr!("Keyboard shortcuts", "Raccourcis clavier")}</span>
            </button>
            <button
                role="menuitem"
                class="ambre-menu-item ambre-menu-help"
                aria-haspopup="dialog"
                on:click=move |_| about_open.set(Openness::Open)
            >
                <Icon icon=icondata::LuCircleHelp />
                <span>{ambre_chrome::commands::tr!("Help", "Aide")}</span>
            </button>
        </ambre_chrome::HeaderMenu>
    }
}

/// The path of the Murmure page that shows `space`.
fn space_path(space: Id<Space>) -> String {
    crate::route::doc_path(DocType::Murmure, space.document_id())
}

/// The navigation: the two views of the list, then the spaces of Murmure
/// (`CHROME-511`, `CHROME-524`). Its foot stays free for the limits of the
/// instance.
fn navigation(rows: Rows, murmure: MurmureRelay, docs: RwSignal<Vec<DocItem>>) -> impl IntoView {
    let place = rows.place;
    let count =
        move |view: ListView| docs.with(|list| list.iter().filter(|d| view.keeps(d)).count());
    let entry = move |target: Place, icon: icondata::Icon| {
        view! {
            <button
                class="ambre-home-nav"
                aria-current=move || (place.get() == target).then_some("page")
                on:click=move |_| place.set(target)
            >
                <Icon icon=icon />
                <span>{target.title()}</span>
                <span class="ambre-home-count">{move || count(target.view())}</span>
            </button>
        }
    };
    view! {
        <nav class="ambre-home-side" aria-label=ambre_chrome::commands::tr!("Places", "Lieux")>
            {entry(Place::Documents, icondata::LuFileText)}
            {entry(Place::Shared, icondata::LuUsers)}
            <h2 class="ambre-home-side-head">
                "Murmure"
                <a rel="external" href=move || murmure_path(murmure)>{ambre_chrome::commands::tr!("Open", "Ouvrir")}</a>
            </h2>
            {spaces(murmure)}
            <span class="ambre-home-grow"></span>
            {move || limit_lines(rows.limits.get(), FootPlace::Navigation)}
        </nav>
    }
}

/// Where the lines of the limits sit.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FootPlace {
    /// The foot of the navigation: the space, its meter, the space left and
    /// the rule.
    Navigation,
    /// The foot of a phone list: the space and the rule.
    Phone,
}

/// The lines of the limits, the same in the foot of the navigation and in
/// the foot of a phone list. A cap shows the space used, its meter and the
/// space left (`CHROME-531`, `CHROME-584`). A retention shows its rule
/// (`CHROME-532`). Each limit shows its own lines alone, and an instance
/// with none shows nothing (`CHROME-586`).
fn limit_lines(limits: ambre_bus::InstanceLimits, place: FootPlace) -> Option<AnyView> {
    if limits.cap.is_none() && limits.retention.is_none() {
        return None;
    }
    let full = limits.cap.is_some_and(ambre_bus::StorageUse::is_full);
    let mut lines: Vec<AnyView> = Vec::new();
    if let Some(space) = limits.cap {
        lines.push(crate::limits::space_view(
            space,
            crate::limits::SpaceTail::None,
        ));
    }
    if let Some(space) = limits.cap.filter(|_| place == FootPlace::Navigation) {
        let max = (space.cap.get() / 1_000_000).to_string();
        let now = (space.stored.get().min(space.cap.get()) / 1_000_000).to_string();
        let width = [&crate::limits::percent(space).to_string(), "%"].concat();
        lines.push(
            view! {
                <div class="ambre-home-meter" role="meter" aria-valuemin="0" aria-valuemax=max aria-valuenow=now aria-label=ambre_chrome::commands::tr!("Storage used", "Stockage utilis\u{e9}")>
                    <i style:width=width></i>
                </div>
            }
            .into_any(),
        );
        lines.push(crate::limits::plain_line(crate::limits::left_line(space)));
    }
    if let Some(span) = limits.retention {
        lines.push(crate::limits::plain_line(crate::limits::rule_sentence(
            span,
        )));
    }
    let class = match (place, full) {
        (FootPlace::Phone, _) => "ambre-home-pfoot",
        (FootPlace::Navigation, false) => "ambre-home-foot",
        (FootPlace::Navigation, true) => "ambre-home-foot ambre-home-foot-full",
    };
    Some(
        view! { <div class=class aria-label=ambre_chrome::commands::tr!("Limits of this instance", "Limites de cette instance")>{lines}</div> }
            .into_any(),
    )
}

/// The notices of the limits above the list. One names each document inside
/// the warning window with its days left (`CHROME-533`). Another says, once
/// the cap of the user is reached, that a change stays on this device
/// (`CHROME-585`).
fn limit_notices(rows: Rows) -> impl IntoView {
    move || {
        let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
        let mut soon: Vec<_> = rows.docs.with(|list| {
            list.iter()
                .filter(|d| ListView::Every.keeps(d))
                .filter_map(|d| match crate::limits::expiry(d.expires_at?, now) {
                    crate::limits::Expiry::Soon { days, .. } => {
                        Some((d.expires_at, d.name.clone(), days))
                    }
                    crate::limits::Expiry::Kept(_) => None,
                })
                .collect()
        });
        soon.sort_by_key(|(at, _, _)| *at);
        let mut notices: Vec<AnyView> = Vec::new();
        if !soon.is_empty() {
            let mut body: Vec<AnyView> = Vec::new();
            for (i, (_, name, days)) in soon.into_iter().enumerate() {
                let lead = if i == 0 { " " } else { ", " };
                body.push(lead.into_any());
                body.push(
                    ComposedName::or_placeholder(name.as_ref())
                        .into_view()
                        .into_any(),
                );
                body.push(
                    [
                        " (",
                        &crate::limits::days_left(days, crate::limits::DaysWords::Bare),
                        ")",
                    ]
                    .concat()
                    .into_any(),
                );
            }
            body.push(
                ambre_chrome::commands::tr!(
                    ". Export a document from its Ambre menu to keep a copy.",
                    ". Exportez un document depuis son menu Ambre pour en garder une copie."
                )
                .into_any(),
            );
            notices.push(crate::limits::notice(crate::limits::NoticeKind::Soon, body));
        }
        if let Some(space) = rows.limits.with(|l| l.cap.filter(|c| c.is_full())) {
            let body = vec![
                [
                    ambre_chrome::commands::tr!(" your account uses ", " votre compte utilise "),
                    &crate::limits::used_line(ambre_bus::StorageUse { stored: space.cap, ..space }),
                    ambre_chrome::commands::tr!(
                        ". A change stays on this device until you free space",
                        ". Une modification reste sur cet appareil jusqu'\u{e0} ce que vous lib\u{e9}riez de l'espace"
                    ),
                ]
                .concat()
                .into_any(),
                view! { <span class="ambre-home-wide">{ambre_chrome::commands::tr!(": delete a document you own", "\u{a0}: supprimez un document dont vous \u{ea}tes propri\u{e9}taire")}</span> }.into_any(),
                ".".into_any(),
            ];
            notices.push(crate::limits::notice(crate::limits::NoticeKind::Full, body));
        }
        notices
    }
}

/// The path of the Murmure page on its first space, or on none.
fn murmure_path(murmure: MurmureRelay) -> String {
    murmure
        .sidebar
        .with(|s| s.spaces().first().copied())
        .map_or_else(
            || crate::route::doc_path(DocType::Murmure, Id::<Document>::mint()),
            space_path,
        )
}

/// The spaces of the user, each a link to Murmure on that space. A space
/// shows its name in bold and one dot, with no count, while one of its
/// channels holds something new (`CHROME-541`, `CHROME-542`).
/// The mark reads the activity answer alone (`CHROME-543`).
fn spaces(murmure: MurmureRelay) -> impl IntoView {
    let heads = murmure.space_heads();
    move || {
        let list = heads.get();
        if list.is_empty() {
            return view! {
                <p class="ambre-home-side-empty">{ambre_chrome::commands::tr!("No space yet.", "Aucun espace pour l'instant.")}</p>
                <a class="ambre-home-nav ambre-home-nav-quiet" rel="external" href=murmure_path(murmure)>
                    <Icon icon=icondata::LuPlus />
                    <span>{ambre_chrome::commands::tr!("Create or join a space", "Cr\u{e9}er ou rejoindre un espace")}</span>
                </a>
            }
            .into_any();
        }
        let rows = list
            .into_iter()
            .map(|head| {
                let active = head.activity == ambre_murmure::SpaceActivity::Active;
                let name = ambre_murmure::chrome::head_name(&head);
                let mark = head.shown_mark();
                let initials = mark
                    .initials
                    .map_or_else(|| "?".to_owned(), Validated::into_string);
                let label = if active {
                    ambre_chrome::commands::trf!("{}, new messages", "{}, nouveaux messages", name)
                } else {
                    name.clone()
                };
                view! {
                    <a
                        class="ambre-home-nav ambre-home-space"
                        class:ambre-home-unread=active
                        rel="external"
                        href=space_path(head.space)
                        aria-label=label
                    >
                        <span class="murmure-space-mark" data-colour=mark.colour.word() aria-hidden="true">{initials}</span>
                        <span>{name}</span>
                        {active.then(|| view! { <span class="ambre-home-udot" aria-hidden="true"></span> })}
                    </a>
                }
            })
            .collect_view();
        view! {
            {rows}
            <a class="ambre-home-nav ambre-home-nav-quiet" rel="external" href=murmure_path(murmure)>
                <Icon icon=icondata::LuPlus />
                <span>{ambre_chrome::commands::tr!("Create or join a space", "Cr\u{e9}er ou rejoindre un espace")}</span>
            </a>
        }
        .into_any()
    }
}

/// What the main column shows. It changes rarely, so the column redraws on a
/// change of it alone. A keystroke redraws the rows it changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Column {
    /// The spaces of Murmure, on a phone.
    Spaces,
    /// The first launch: no document yet (`CHROME-519`).
    Welcome,
    /// The first listing has not arrived (`CHROME-520`).
    Waiting,
    /// The first listing failed (`CHROME-587`).
    Failed(ambre_core::ApiFailure),
    /// The list, or what a query found.
    List,
}

/// The main column: the first launch, the spaces of a phone, or the heading,
/// the creation row and the list.
fn main_column(
    rows: Rows,
    wiring: HomeWiring,
    create: Callback<DocType>,
    open_file: Callback<()>,
) -> impl IntoView {
    let Rows {
        docs, query, place, ..
    } = rows;
    let listed = wiring.state.listed;
    let arranged = Memo::new(move |_| {
        let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
        docs.with(|list| query.with(|q| doc_list::arrange(list, q, place.get().view(), now)))
    });
    let column = Memo::new(move |_| {
        if place.get() == Place::Murmure {
            return Column::Spaces;
        }
        match listed.get() {
            Listing::Waiting => return Column::Waiting,
            Listing::Failed(failure) => return Column::Failed(failure),
            Listing::Arrived => {}
        }
        if query.with(String::is_empty)
            && docs.with(|list| !list.iter().any(|d| ListView::Every.keeps(d)))
        {
            Column::Welcome
        } else {
            Column::List
        }
    });
    let searching = move || query.with(|q| !q.trim().is_empty());
    let title = move || {
        if searching() {
            ambre_chrome::commands::trf!(
                "Results for \"{}\"",
                "R\u{e9}sultats pour \u{ab}\u{a0}{}\u{a0}\u{bb}",
                query.get()
            )
        } else {
            place.get().title().to_owned()
        }
    };
    let counted = move || {
        arranged.with(|found| match found.len() {
            1 => ambre_chrome::commands::tr!("1 document", "1 document").to_owned(),
            n => ambre_chrome::commands::trf!("{} documents", "{} documents", n),
        })
    };
    // One polite status line says what the list holds: the wait, the count a
    // query lists, or that it answers nothing (`CHROME-123`).
    let status = move || match column.get() {
        Column::Waiting => ambre_chrome::commands::tr!(
            "Loading your documents...",
            "Chargement de vos documents..."
        )
        .to_owned(),
        Column::Failed(_) => String::new(),
        _ if !searching() => String::new(),
        _ if arranged.with(Vec::is_empty) => no_match(&query.get()),
        _ => counted(),
    };
    move || {
        let shown = column.get();
        let body = match shown {
            Column::Spaces => {
                return view! { <div class="ambre-home-spaces">{spaces(wiring.murmure)}</div> }.into_any();
            }
            Column::Welcome => return welcome(create, open_file, wiring.murmure).into_any(),
            Column::Failed(failure) => list_failed(failure, listed, rows.to_logic).into_any(),
            Column::Waiting => (0..7)
                .map(|_| view! { <div class="ambre-home-skel" aria-hidden="true"><i class="t"></i><i></i><i></i><i></i></div> })
                .collect_view()
                .into_any(),
            Column::List => view! {
                <Show
                    when=move || searching() && arranged.with(Vec::is_empty)
                    fallback=move || list(rows, arranged)
                >
                    {no_result(query)}
                </Show>
            }
            .into_any(),
        };
        view! {
            <div class="ambre-home-mhead">
                <h1>{title}</h1>
                {matches!(shown, Column::List).then(|| view! { <span class="ambre-home-mcount">{counted}</span> })}
            </div>
            <Show when=move || place.get() == Place::Documents && !searching()>
                {creation_row(create, open_file)}
            </Show>
            <Show when=move || rows.link() == Network::Down>
                <div class="ambre-home-notice ambre-home-notice-off" role="status">
                    <Icon icon=icondata::LuCloudOff />
                    <div>
                        <b>{ambre_chrome::commands::tr!("Offline.", "Hors ligne.")}</b>
                        " "
                        {ambre_chrome::commands::tr!(
                            "The list is the one this device last received. A document this device holds opens; the others need the network. A new document opens now and reaches the relay with the link.",
                            "La liste est la derni\u{e8}re que cet appareil a re\u{e7}ue. Un document que cet appareil d\u{e9}tient s'ouvre ; les autres demandent le r\u{e9}seau. Un nouveau document s'ouvre tout de suite et rejoint le relais avec le lien."
                        )}
                    </div>
                </div>
            </Show>
            {limit_notices(rows)}
            <p class="ambre-home-status" role="status">{status}</p>
            {body}
            {move || (shown == Column::List).then(|| view! { <div class="ambre-home-phone">{limit_lines(rows.limits.get(), FootPlace::Phone)}</div> })}
        }
        .into_any()
    }
}

/// The bad notice of `research/mockups/launcher.html`, the one of a full
/// storage: a failed or a partial listing reads in it (`CHROME-587`,
/// `CHROME-588`). `act` follows the words.
fn bad_notice(class: &'static str, head: &'static str, line: String, act: AnyView) -> AnyView {
    view! {
        <div class=class role="alert">
            <Icon icon=icondata::LuCloudOff />
            <div><b>{head}</b>" "{line}{act}</div>
        </div>
    }
    .into_any()
}

/// A first listing that failed: the failure in its words, and Retry, which
/// asks the listing again (`CHROME-587`, `CHROME-590`).
fn list_failed(
    failure: ambre_core::ApiFailure,
    listed: RwSignal<Listing>,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> AnyView {
    let retry = move |_| {
        let sent = to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::ListDocuments,
            })
        });
        // A refused send leaves the failure and Retry in place (`BUS-018`).
        if sent.accepted() {
            listed.set(Listing::Waiting);
        }
    };
    let mut line = ambre_chrome::commands::failure::api(&failure);
    line.push('.');
    bad_notice(
        "ambre-home-notice ambre-home-notice-bad ambre-home-list-failed",
        ambre_chrome::commands::tr!(
            "Your documents did not load:",
            "Vos documents ne se sont pas charg\u{e9}s\u{a0}:"
        ),
        line,
        view! {
            <div class="ambre-home-notice-act">
                <button class="ambre-home-btn ambre-home-retry" on:click=retry>
                    {ambre_chrome::commands::tr!("Retry", "R\u{e9}essayer")}
                </button>
            </div>
        }
        .into_any(),
    )
}

/// The words that name each entry the last listing dropped by its document,
/// `None` when it dropped none (`CHROME-588`).
pub(crate) fn unreadable_names(dropped: &[Option<Id<Document>>]) -> Option<String> {
    (!dropped.is_empty()).then(|| {
        let mut names = String::new();
        for entry in dropped {
            if !names.is_empty() {
                names.push_str(", ");
            }
            match entry {
                Some(document_id) => names.push_str(&document_id.to_string()),
                None => names.push_str(ambre_chrome::commands::tr!("(no id)", "(sans id)")),
            }
        }
        names.push('.');
        names
    })
}

/// The notice that names the entries the last listing dropped, in the words
/// of [`unreadable_names`].
fn unreadable_notice(names: &Option<String>) -> Option<AnyView> {
    names.as_ref().map(|names| {
        bad_notice(
            "ambre-home-notice ambre-home-notice-bad ambre-home-unreadable",
            ambre_chrome::commands::tr!(
                "Unreadable, left out of the list:",
                "Illisibles, \u{e9}cart\u{e9}s de la liste\u{a0}:"
            ),
            names.clone(),
            ().into_any(),
        )
    })
}

/// The words of a query that answers nothing.
fn no_match(query: &str) -> String {
    ambre_chrome::commands::trf!(
        "No document name contains \"{}\".",
        "Aucun nom de document ne contient \u{ab}\u{a0}{}\u{a0}\u{bb}.",
        query
    )
}

/// A query that answers nothing says so, and says that the search reads the
/// names alone (`CHROME-124`, `CHROME-521`).
fn no_result(query: RwSignal<String>) -> impl IntoView {
    view! {
        <div class="ambre-home-nores">
            <Icon icon=icondata::LuSearch />
            <h2>{move || no_match(&query.get())}</h2>
            <p>{ambre_chrome::commands::tr!(
                "The search reads the names alone. The contents stay encrypted on each device, so no server can search them.",
                "La recherche lit les noms seuls. Les contenus restent chiffr\u{e9}s sur chaque appareil, et aucun serveur ne peut y chercher."
            )}</p>
            <button class="ambre-home-btn" on:click=move |_| query.set(String::new())>
                {ambre_chrome::commands::tr!("Clear the search", "Effacer la recherche")}
                <kbd class="ambre-kbd">"Esc"</kbd>
            </button>
        </div>
    }
}

/// One control per creatable kind under its generic label, then the open of
/// a file (`CHROME-510`). A press says that it opens, until the page leaves.
fn creation_row(create: Callback<DocType>, open_file: Callback<()>) -> impl IntoView {
    let busy = RwSignal::new(None::<DocType>);
    view! {
        <div class="ambre-home-create" role="group" aria-label=ambre_chrome::commands::tr!("New", "Nouveau")>
            {DocType::creatable()
                .iter()
                .map(|&kind| view! {
                    <button
                        class="ambre-home-create-btn"
                        data-kind=kind.as_str()
                        class:ambre-home-busy=move || busy.get() == Some(kind)
                        on:click=move |_| {
                            busy.set(Some(kind));
                            create.run(kind);
                        }
                    >
                        {move || if busy.get() == Some(kind) {
                            view! {
                                <span class="ambre-home-spin" aria-hidden="true"></span>
                                {ambre_chrome::commands::trf!(
                                    "Opening a new {}...",
                                    "Ouverture : {}...",
                                    kind.generic_label().to_lowercase()
                                )}
                            }
                            .into_any()
                        } else {
                            view! { {tile(kind)} {new_label(kind)} }.into_any()
                        }}
                    </button>
                })
                .collect_view()}
            <button class="ambre-home-create-btn ambre-home-create-file" on:click=move |_| open_file.run(())>
                <Icon icon=icondata::LuFileUp />
                {open_file_label()}
            </button>
        </div>
    }
}

/// The first launch: each creatable kind with what it makes, then the other
/// ways in. One line says what the relay cannot read (`CHROME-519`).
fn welcome(
    create: Callback<DocType>,
    open_file: Callback<()>,
    murmure: MurmureRelay,
) -> impl IntoView {
    view! {
        <div class="ambre-home-welcome">
            <h1>{ambre_chrome::commands::tr!("Create your first document", "Cr\u{e9}ez votre premier document")}</h1>
            <p class="ambre-home-lede">{ambre_chrome::commands::tr!(
                "Every document you create or someone shares with you shows here, the most recent first.",
                "Chaque document que vous cr\u{e9}ez ou qu'on partage avec vous s'affiche ici, le plus r\u{e9}cent d'abord."
            )}</p>
            <div class="ambre-home-kinds">
                {DocType::creatable()
                    .iter()
                    .map(|&kind| view! {
                        <button class="ambre-home-kind" data-kind=kind.as_str() on:click=move |_| create.run(kind)>
                            {tile(kind)}
                            <b>{new_label(kind)}</b>
                            <span>{purpose(kind)}</span>
                        </button>
                    })
                    .collect_view()}
            </div>
            <div class="ambre-home-alt">
                <button class="ambre-home-alt-file" on:click=move |_| open_file.run(())>
                    {ambre_chrome::commands::tr!("Open an .ambre file from this device", "Ouvrir un fichier .ambre de cet appareil")}
                </button>
                <a rel="external" href=move || murmure_path(murmure)>
                    {ambre_chrome::commands::tr!("Join a space with an invite link", "Rejoindre un espace par un lien d'invitation")}
                </a>
            </div>
            <p class="ambre-home-zk">
                <Icon icon=icondata::LuLock />
                <span>{ambre_chrome::commands::tr!(
                    "Names and contents are encrypted on this device before they leave it. The server stores them and can read none of them.",
                    "Les noms et les contenus sont chiffr\u{e9}s sur cet appareil avant de le quitter. Le serveur les stocke et ne peut en lire aucun."
                )}</span>
            </p>
        </div>
    }
}

/// The list: the heads of its columns, then one row per document under the
/// heading of its band. Every row stays in the page (`CHROME-535`). A row
/// keeps its nodes while its document, its band and its view stay.
fn list(rows: Rows, arranged: Memo<Vec<doc_list::Row>>) -> impl IntoView {
    let shared = move || rows.place.get() == Place::Shared && rows.query.with(String::is_empty);
    let keyed = move || {
        let shown = if shared() {
            Shown::Shared
        } else {
            Shown::Every
        };
        arranged.with(|found| {
            found
                .iter()
                .map(|row| (row.clone(), shown))
                .collect::<Vec<_>>()
        })
    };
    view! {
        <div class="ambre-home-cols" class:ambre-home-list-expiring=move || rows.limits.with(|l| l.retention.is_some()) aria-hidden="true">
            <span></span>
            <span>{ambre_chrome::commands::tr!("Name", "Nom")}</span>
            <span>{move || if shared() { ambre_chrome::commands::tr!("Shared by", "Partag\u{e9} par") } else { ambre_chrome::commands::tr!("Sharing", "Partage") }}</span>
            <span>{ambre_chrome::commands::tr!("Edited", "Modifi\u{e9}")}</span>
            <span>{move || rows.limits.with(|l| l.retention.is_some()).then(|| ambre_chrome::commands::tr!("Expires", "Expire"))}</span>
            <span></span>
        </div>
        <ul class="ambre-home-list" class:ambre-home-list-expiring=move || rows.limits.with(|l| l.retention.is_some())>
            <For
                each=keyed
                key=|(row, shown)| (row.doc.document_id, row.doc.name.clone(), row.doc.updated_at, row.opens, *shown)
                children=move |(row, shown): (doc_list::Row, Shown)| {
                    let heading = row.opens.map(|band: Recency| view! {
                        <li role="presentation"><h2 class="ambre-home-band">{band.heading()}</h2></li>
                    });
                    (heading, list_row(rows, row.doc, shown))
                }
            />
        </ul>
    }
}

/// Whether the rows show the view of the documents shared with the user,
/// which gives the owner and the role in their middle column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shown {
    Every,
    Shared,
}

/// The words the accessible name of a row reads after its name
/// (`CHROME-515`). These are its kind label and its last write, then the
/// owner, the members or the role it shows.
fn row_details(doc: &DocItem, owner: Option<&str>, shared: Shown) -> String {
    let mut parts = vec![
        doc.doc_type.generic_label().to_owned(),
        ambre_chrome::commands::trf!("edited {}", "modifi\u{e9} {}", rel_time(doc.updated_at)),
    ];
    if doc.role != Role::Owner {
        if let Some(owner) = owner {
            parts.push(ambre_chrome::commands::trf!(
                "shared by {}",
                "partag\u{e9} par {}",
                owner
            ));
        }
    } else if doc.member_count.is_shared() {
        parts.push(ambre_chrome::commands::trf!(
            "shared with {}",
            "partag\u{e9} avec {}",
            doc.member_count.get().saturating_sub(1)
        ));
    }
    if shared == Shown::Shared {
        parts.push(role_word(doc.role).to_owned());
    }
    parts.join(", ")
}

/// The word of the role of the user, in Shared with me (`CHROME-513`).
fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => ambre_chrome::commands::tr!("Owner", "Propri\u{e9}taire"),
        Role::Editor => ambre_chrome::commands::tr!("Editor", "\u{c9}diteur"),
        Role::Viewer | Role::Admin | Role::Member => {
            ambre_chrome::commands::tr!("Viewer", "Lecteur")
        }
    }
}

/// How long a press must hold to open the menu of a row on a touch screen.
const LONG_PRESS: ambre_core::TimeSpan<ambre_core::Ms> = ambre_core::TimeSpan::new(500);

/// One row: the kind tile, the name as a link, the sharing, the last write
/// and the More control. The More control takes no stop of the Tab key: the
/// row takes one, on its name (`CHROME-517`).
fn list_row(rows: Rows, doc: DocItem, shared: Shown) -> impl IntoView {
    let id = doc.document_id;
    let kind = doc.doc_type;
    let path = crate::route::doc_path(kind, id);
    // The owner's name arrives once the relay answers (`CHROME-538`), so the
    // row reads it again then.
    let owner = doc.owner;
    let owner_name = move || {
        rows.owners
            .with(|o| o.name_of(owner).map(|n| n.as_str().to_owned()))
    };
    let label = {
        let doc = doc.clone();
        move || {
            let mut details = row_details(&doc, owner_name().as_deref(), shared);
            if rows.reach(id) == Reach::NeedsNetwork {
                details.push_str(ambre_chrome::commands::tr!(
                    ", needs the network",
                    ", demande le r\u{e9}seau"
                ));
            }
            ComposedName::or_placeholder(doc.name.as_ref()).accessible_name(&details)
        }
    };
    let open = Callback::new(move |()| rows.menu_for.set(Some(id)));
    let navigate = use_navigate();
    let on_name = move |ev: web_sys::MouseEvent| {
        // A modified click is the browser's: a new tab, for example
        // (`CHROME-514`).
        let modified =
            ev.button() != 0 || ev.ctrl_key() || ev.meta_key() || ev.shift_key() || ev.alt_key();
        // A row this device holds no copy of opens nothing while the link
        // is down (`CHROME-529`): the open would only fail.
        let away = untrack(|| rows.reach(id)) == Reach::NeedsNetwork;
        if !modified || away {
            ev.prevent_default();
        }
        if !modified && !away {
            crate::landing::open_document(&navigate, kind, id, rows.booted);
        }
    };
    let timer = StoredValue::new_local(None::<i32>);
    let cancel_press = move || {
        if let (Some(handle), Some(window)) = (timer.get_value(), web_sys::window()) {
            window.clear_timeout_with_handle(handle);
        }
        timer.set_value(None);
    };
    let on_pointerdown = move |ev: web_sys::PointerEvent| {
        if ev.pointer_type() != "touch" {
            return;
        }
        cancel_press();
        let fire = wasm_bindgen::closure::Closure::once_into_js(move || open.run(()));
        timer.set_value(web_sys::window().and_then(|w| {
            w.set_timeout_with_callback_and_timeout_and_arguments_0(
                fire.unchecked_ref(),
                LONG_PRESS.to_timer_i32(),
            )
            .ok()
        }));
    };
    let name_view = {
        let name = doc.name.clone();
        let query = rows.query;
        move || {
            let named = name.as_ref().filter(|n| !n.as_str().trim().is_empty());
            let Some(name) = named else {
                return view! { <span class="ambre-home-untitled">{ComposedName::or_placeholder(None).into_view()}</span> }.into_any();
            };
            match query.with(|q| {
                doc_list::marked(name.as_str(), q)
                    .map(|m| (m.before.to_owned(), m.hit.to_owned(), m.after.to_owned()))
            }) {
                Some((before, hit, after)) => {
                    view! { {before}<mark>{hit}</mark>{after} }.into_any()
                }
                None => name.as_str().to_owned().into_any(),
            }
        }
    };
    let sharing = {
        let doc = doc.clone();
        move || sharing_view(&doc, owner_name(), shared)
    };
    let menu_open = move || rows.menu_for.get() == Some(id);
    view! {
        <li
            class="ambre-home-row"
            class:ambre-home-hl=menu_open
            class:ambre-home-away=move || rows.reach(id) == Reach::NeedsNetwork
            on:contextmenu=move |ev| {
                ev.prevent_default();
                open.run(());
            }
            on:pointerdown=on_pointerdown
            on:pointerup=move |_| cancel_press()
            on:pointercancel=move |_| cancel_press()
            on:pointerleave=move |_| cancel_press()
        >
            {tile(kind)}
            <Show
                when=move || rows.renaming.get() == Some(id)
                fallback=move || view! {
                    <a
                        class="ambre-home-name"
                        href=path.clone()
                        rel="external"
                        aria-label=label.clone()
                        on:click=on_name.clone()
                        on:keydown=move |ev| {
                            // `Shift+F10` opens the menu, as on the content
                            // (`CHROME-516`).
                            if ev.shift_key() && ev.key() == "F10" {
                                ev.prevent_default();
                                open.run(());
                            }
                        }
                    >
                        {name_view.clone()}
                    </a>
                }
            >
                {rename_field(rows, id)}
            </Show>
            <span class="ambre-home-line2">
                <span class="ambre-home-kindlabel">{kind.generic_label()}</span>
                <span class="ambre-home-meta ambre-home-sharing">{sharing}</span>
                <span class="ambre-home-meta ambre-home-edited" class:ambre-home-net=move || rows.reach(id) == Reach::NeedsNetwork>
                    {move || if rows.reach(id) == Reach::NeedsNetwork {
                        view! {
                            <Icon icon=icondata::LuCloudOff />
                            {ambre_chrome::commands::tr!("Needs the network", "Demande le r\u{e9}seau")}
                        }
                        .into_any()
                    } else {
                        rel_time(doc.updated_at).into_any()
                    }}
                </span>
                {expiry_chip(rows, doc.expires_at)}
            </span>
            <button
                class="ambre-home-more"
                tabindex="-1"
                aria-label=ComposedName::or_placeholder(doc.name.as_ref())
                    .accessible_name(ambre_chrome::commands::tr!("more actions", "plus d'actions"))
                aria-haspopup="menu"
                aria-expanded=move || if menu_open() { "true" } else { "false" }
                on:click=move |_| rows.menu_for.update(|m| *m = if *m == Some(id) { None } else { Some(id) })
            >
                <Icon icon=icondata::LuEllipsis />
            </button>
            <Show when=menu_open>
                {row_menu(rows, doc.clone())}
            </Show>
        </li>
    }
}

/// The expiry of a row: the date the relay deletes its document, and inside
/// the warning window the days left in the accent colour (`CHROME-488`).
/// No retention, no chip (`CHROME-586`).
fn expiry_chip(rows: Rows, expires_at: Option<Instant<Relayed>>) -> impl IntoView {
    move || {
        let retention = rows.limits.with(|l| l.retention)?;
        Some(crate::limits::chip_view(
            expires_at?,
            retention,
            crate::limits::ChipPlace::Row,
        ))
    }
}

/// The middle column of a row. It gives the member count of a document the
/// user owns, and Shared by and the owner's name otherwise (`CHROME-538`).
/// Shared with me gives the owner and the role of the user (`CHROME-513`).
fn sharing_view(doc: &DocItem, owner: Option<String>, shared: Shown) -> impl IntoView + use<> {
    if doc.role != Role::Owner {
        let owner = owner.unwrap_or_default();
        return if shared == Shown::Shared {
            view! {
                <span class="ambre-home-owner">{owner}</span>
                <span class="ambre-home-role">{role_word(doc.role)}</span>
            }
            .into_any()
        } else {
            view! {
                <span class="ambre-home-owner">
                    {(!owner.is_empty()).then(|| ambre_chrome::commands::trf!("Shared by {}", "Partag\u{e9} par {}", owner))}
                </span>
            }
            .into_any()
        };
    }
    if doc.member_count.is_shared() {
        let count = doc.member_count.get();
        view! {
            <Icon icon=icondata::LuUsers />
            <span>{count}</span>
            <span class="ambre-home-phone">{ambre_chrome::commands::tr!(" members", " membres")}</span>
        }
        .into_any()
    } else {
        view! { <span class="ambre-home-alone">{ambre_chrome::commands::tr!("Only you", "Vous seul")}</span> }.into_any()
    }
}

/// The menu of a row: Open, Open in a new tab, Rename, then Delete or Leave,
/// as the role allows (`CHROME-518`, `CHROME-540`). While the home is
/// offline, Rename, Delete and Leave show unavailable and say that they wait
/// for the network (`CHROME-530`, `CHROME-578`). Open and Open in a new tab
/// show unavailable too on a row that needs the network (`CHROME-529`). A
/// phone lays it out as a sheet.
fn row_menu(rows: Rows, doc: DocItem) -> impl IntoView {
    let id = doc.document_id;
    let kind = doc.doc_type;
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            ambre_chrome::focus_first_item(&menu);
        }
    });
    let close = move || rows.menu_for.set(None);
    let offline = untrack(|| rows.link()) == Network::Down;
    let away = untrack(|| rows.reach(id)) == Reach::NeedsNetwork;
    let navigate = use_navigate();
    let name = ComposedName::or_placeholder(doc.name.as_ref());
    let head_id = format!("ambre-home-menu-{id}");
    let labelled_by = head_id.clone();
    let entries = doc_list::row_actions(doc.role)
        .into_iter()
        .map(|action| {
            let navigate = navigate.clone();
            let name = name.clone();
            let (icon, words, class) = match action {
                RowAction::Open => (icondata::LuExternalLink, ambre_chrome::commands::tr!("Open", "Ouvrir"), "ambre-home-open"),
                RowAction::OpenInNewTab => (icondata::LuLink, ambre_chrome::commands::tr!("Open in a new tab", "Ouvrir dans un nouvel onglet"), "ambre-home-open-tab"),
                RowAction::Rename => (icondata::LuPencil, ambre_chrome::commands::tr!("Rename", "Renommer"), "ambre-home-rename"),
                RowAction::Delete => (icondata::LuTrash2, ambre_chrome::commands::tr!("Delete...", "Supprimer..."), "ambre-home-delete"),
                RowAction::Leave => (icondata::LuLogOut, ambre_chrome::commands::tr!("Leave...", "Quitter..."), "ambre-home-leave"),
            };
            // A rename, a delete and a leave wait for the network
            // (`CHROME-530`, `CHROME-540`). An open of a document this device
            // holds no copy of would fail (`CHROME-529`).
            let waits = match action {
                RowAction::Rename | RowAction::Delete | RowAction::Leave => offline,
                RowAction::Open | RowAction::OpenInNewTab => away,
            };
            let run = move |_| {
                close();
                match action {
                    RowAction::Open => crate::landing::open_document(&navigate, kind, id, rows.booted),
                    RowAction::OpenInNewTab => {
                        if let Some(window) = web_sys::window() {
                            let _ = window.open_with_url_and_target(&crate::route::doc_path(kind, id), "_blank");
                        }
                    }
                    RowAction::Rename => rows.renaming.set(Some(id)),
                    RowAction::Delete => rows.pending_delete.set(Some((id, name.clone()))),
                    RowAction::Leave => rows.pending_leave.set(Some((id, name.clone()))),
                }
            };
            let parts = matches!(action, RowAction::Delete | RowAction::Leave);
            view! {
                {parts.then(|| view! { <hr class="ambre-menu-sep" /> })}
                <button role="menuitem" class=format!("ambre-menu-item {class}") disabled=waits on:click=run>
                    <Icon icon=icon />
                    <span>{words}</span>
                </button>
            }
        })
        .collect_view();
    // The mockup draws the note of the network above the note of the role.
    let network_note = offline.then(|| {
        ambre_chrome::commands::tr!(
            "Offline: a rename, a delete and a leave wait for the network.",
            "Hors ligne : un renommage, une suppression et un d\u{e9}part attendent le r\u{e9}seau."
        )
    });
    // Leave stands in for Delete, so only a viewer is told what it cannot do.
    let role_note = match doc.role {
        Role::Owner | Role::Editor => None,
        Role::Viewer | Role::Admin | Role::Member => Some(ambre_chrome::commands::tr!(
            "You can view this document: an editor renames it.",
            "Vous pouvez lire ce document : un \u{e9}diteur le renomme."
        )),
    };
    view! {
        <div class="ambre-home-scrim ambre-home-menu-scrim" on:click=move |_| close()></div>
        <div
            class="ambre-home-rowmenu"
            role="menu"
            aria-labelledby=labelled_by
            node_ref=menu_ref
            on:keydown=move |ev| {
                if let Some(menu) = menu_ref.get_untracked() {
                    ambre_chrome::on_menu_keydown(&ev, &menu, close);
                }
            }
        >
            <div class="ambre-home-sheet-head">
                {tile(kind)}
                <b id=head_id>{name.into_view()}</b>
            </div>
            {entries}
            {[network_note, role_note].into_iter().flatten().map(|note| view! { <p class="ambre-home-menu-note">{note}</p> }).collect_view()}
        </div>
    }
}

/// The name of a row as a field, seeded with the name, sent on Enter or on a
/// blur. A name past its budget is refused with the field left open
/// (`SYNC-178`).
fn rename_field(rows: Rows, id: Id<Document>) -> impl IntoView {
    let field_ref = NodeRef::<leptos::html::Input>::new();
    let seed = rows.docs.with_untracked(|list| {
        list.iter()
            .find(|d| d.document_id == id)
            .and_then(|d| d.name.as_ref().map(|n| n.as_str().to_owned()))
            .unwrap_or_default()
    });
    Effect::new(move |_| {
        if let Some(field) = field_ref.get() {
            let _ = field.focus();
            field.select();
        }
    });
    let commit = move || {
        let Some(field) = field_ref.get_untracked() else {
            return;
        };
        let Ok(name) = Validated::<ambre_core::Name>::parse(field.value().trim()) else {
            rows.toasts.warning(ambre_core::NAME_TOO_LONG);
            return;
        };
        rows.renaming.set(None);
        if ambre_core::name_is_empty(&name) {
            return;
        }
        let sent = rows.to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::RenameDocument {
                    document_id: id,
                    name: name.clone(),
                },
            })
        });
        // Optimistic; the relay re-lists on `DocumentRenamed`. A refused
        // rename keeps the old name (`BUS-018`).
        if sent.accepted() {
            rows.docs.update(|v| {
                if let Some(item) = v.iter_mut().find(|x| x.document_id == id) {
                    item.name = Some(name);
                }
            });
        }
    };
    view! {
        <input
            class="ambre-home-rename-field"
            node_ref=field_ref
            aria-label=ambre_chrome::commands::tr!("Name", "Nom")
            value=seed
            on:keydown=move |e| match e.key().as_str() {
                "Enter" => commit(),
                "Escape" => rows.renaming.set(None),
                _ => {}
            }
            on:blur=move |_| {
                if rows.renaming.get_untracked() == Some(id) {
                    commit();
                }
            }
        />
    }
}

/// The confirmation every delete passes through (`CHROME-041`).
///
/// A row only sets `pending`: the modal names the target, and only its
/// confirming action runs `on_confirm`. Cancel, Escape and the backdrop clear
/// `pending` and dispatch nothing.
#[component]
pub(crate) fn DeleteConfirm(
    /// The document a row asked to delete, with the name to confirm against.
    pending: RwSignal<Option<(Id<Document>, ComposedName)>>,
    /// The dispatch, run with the confirmed document.
    on_confirm: Callback<Id<Document>>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(pending.get().is_some())));
    let on_close = Callback::new(move |()| pending.set(None));
    let confirm = move |_| {
        if let Some((document_id, _)) = pending.get_untracked() {
            on_confirm.run(document_id);
        }
        pending.set(None);
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=on_close
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog")}
        >
            <h3>{ambre_chrome::commands::tr!("Delete document?", "Supprimer le document\u{a0}?")}</h3>
            <p>
                "\""
                {move || pending.get().map(|(_, label)| label.into_view())}
                {ambre_chrome::commands::tr!(
                    "\" will be permanently deleted. This cannot be undone.",
                    "\" sera supprim\u{e9} d\u{e9}finitivement. Cette action est irr\u{e9}versible."
                )}
            </p>
            <div class="ambre-confirm-actions">
                <button class="ambre-btn-secondary" on:click=move |_| pending.set(None)>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button class="ambre-btn-danger" on:click=confirm>
                    {ambre_chrome::commands::tr!("Delete", "Supprimer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// The confirmation every departure from a row passes through
/// (`CHROME-540`). It names the document, and says what the share dialog says
/// of a departure: only an owner can invite the member back.
///
/// A row only sets `pending`: only the confirming action runs `on_confirm`.
/// Cancel, Escape and the backdrop clear `pending` and dispatch nothing.
#[component]
pub(crate) fn LeaveConfirm(
    /// The document a row asked to leave, with its name.
    pending: RwSignal<Option<(Id<Document>, ComposedName)>>,
    /// The dispatch, run with the confirmed document.
    on_confirm: Callback<Id<Document>>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(pending.get().is_some())));
    let on_close = Callback::new(move |()| pending.set(None));
    let confirm = move |_| {
        if let Some((document_id, _)) = pending.get_untracked() {
            on_confirm.run(document_id);
        }
        pending.set(None);
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=on_close
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog")}
        >
            <h3>{move || pending.get().map(|(_, label)| label.into_view())}</h3>
            <p>
                {ambre_chrome::commands::tr!(
                    "Only an owner can invite you back.",
                    "Seul un propri\u{e9}taire peut vous inviter \u{e0} nouveau."
                )}
            </p>
            <div class="ambre-confirm-actions">
                <button class="ambre-btn-secondary" on:click=move |_| pending.set(None)>
                    {ambre_chrome::commands::tr!("Cancel", "Annuler")}
                </button>
                <button class="ambre-btn-danger" on:click=confirm>
                    {ambre_chrome::commands::tr!("Leave document", "Quitter le document")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// Formats the relay's last write as a coarse relative time ("2 h ago"). No
/// relay time renders as an empty string rather than a fake date.
///
/// The reader's clock meets the relay's through `Instant::age_at` alone, for
/// display: a reader whose clock runs behind reads "just now".
fn rel_time(updated_at: Option<Instant<Relayed>>) -> String {
    let Some(updated_at) = updated_at else {
        return String::new();
    };
    let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
    let age_s = updated_at.age_at(now).to_floor::<Sec>().get();
    if age_s < 60 {
        ambre_chrome::commands::tr!("just now", "\u{e0} l'instant").to_owned()
    } else if age_s < 3600 {
        ambre_chrome::commands::trf!("{} min ago", "il y a {}\u{a0}min", age_s / 60)
    } else if age_s < 86_400 {
        ambre_chrome::commands::trf!("{} h ago", "il y a {}\u{a0}h", age_s / 3600)
    } else if age_s < 2_592_000 {
        ambre_chrome::commands::trf!("{} d ago", "il y a {}\u{a0}j", age_s / 86_400)
    } else {
        ambre_chrome::commands::trf!("{} mo ago", "il y a {}\u{a0}mois", age_s / 2_592_000)
    }
}

#[cfg(test)]
impl HomeWiring {
    /// A home wired to nothing of a shell: a fresh Murmure chrome, no user,
    /// and dialogs no one opens.
    pub(crate) fn detached() -> Self {
        Self {
            state: HomeState::new(),
            murmure: MurmureRelay::new(),
            me: RwSignal::new(None),
            members: RwSignal::new(Vec::new()),
            theme: RwSignal::new(ambre_canvas::Theme::Light),
            on_theme: Callback::new(|()| {}),
            settings_open: RwSignal::new(Openness::Closed),
            about_open: RwSignal::new(Openness::Closed),
            table: &[],
        }
    }
}

// -- Tests (wasm tier) -------------------------------------------------------
// Each mounts the home into a real headless Chrome document and drives it
// through `web-sys` (`just test-wasm`). The layout and the colours read the
// shell stylesheet in a frame of a set width and theme.
#[cfg(test)]
mod tests {
    use super::*;
    use ambre_bus::{ChannelActivity, ChannelPlace, MemberChannel, Unread};
    use ambre_core::id::Channel;
    use ambre_core::{Count, Instant, Members};
    use leptos::mount::mount_to;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn document() -> web_sys::Document {
        web_sys::window().unwrap().document().unwrap()
    }

    /// Yield to the event loop, so leptos flushes what a change scheduled.
    async fn sleep(ms: i32) {
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms)
                .unwrap();
        });
        let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
    }

    async fn tick() {
        sleep(0).await;
    }

    fn click(el: &web_sys::Element) {
        el.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
    }

    /// A bubbling keydown of `key` on `target`, with Ctrl and Shift as given.
    fn press(target: &web_sys::EventTarget, key: &str, ctrl: bool, shift: bool) {
        let init = web_sys::KeyboardEventInit::new();
        init.set_key(key);
        init.set_ctrl_key(ctrl);
        init.set_shift_key(shift);
        init.set_bubbles(true);
        init.set_cancelable(true);
        let ev =
            web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init).unwrap();
        target.dispatch_event(&ev).unwrap();
    }

    /// The text of every node `selector` finds under `root`, trimmed, in
    /// document order.
    fn texts(root: &web_sys::Element, selector: &str) -> Vec<String> {
        let nodes = root.query_selector_all(selector).unwrap();
        (0..nodes.length())
            .filter_map(|i| nodes.item(i))
            .map(|n| n.text_content().unwrap_or_default().trim().to_owned())
            .collect()
    }

    fn one(root: &web_sys::Element, selector: &str) -> web_sys::Element {
        root.query_selector(selector)
            .unwrap()
            .unwrap_or_else(|| panic!("no `{selector}`"))
    }

    fn count(root: &web_sys::Element, selector: &str) -> u32 {
        root.query_selector_all(selector).unwrap().length()
    }

    /// A document of `kind`, last written `age_ms` ago, the user holding
    /// `role` in it.
    fn doc(name: Option<&str>, kind: DocType, age_ms: u64, role: Role) -> DocItem {
        DocItem {
            document_id: Id::<Document>::mint(),
            doc_type: kind,
            name: name.map(|n| Validated::<ambre_core::Name>::parse(n).unwrap()),
            updated_at: Some(Instant::<Relayed>::new(js_sys::Date::now() as u64 - age_ms)),
            member_count: Count::<Members>::ONE,
            role,
            owner: None,
            expires_at: None,
        }
    }

    /// A document `owner` owns and shares with the user as `role`.
    fn shared(name: &str, role: Role, owner: Id<User>) -> DocItem {
        DocItem {
            owner: Some(owner),
            member_count: Count::<Members>::new(2),
            ..doc(Some(name), DocType::Prose, 3_600_000, role)
        }
    }

    /// The members of a document, its owner `owner` named `name`.
    fn owner_list(owner: Id<User>, name: &str) -> Vec<MemberInfo> {
        vec![MemberInfo {
            user_id: owner,
            display_name: Validated::<ambre_core::DisplayName>::parse(name.to_owned()).unwrap(),
            email: ambre_core::Email::from("owner@example.org"),
            role: Role::Owner,
            standing: ambre_bus::MemberStanding::Verified,
        }]
    }

    /// A home mounted in its own container, and what it sent.
    struct Mounted {
        root: web_sys::Element,
        rx: ambre_bus::conduit::Receiver<LogicCommand>,
        docs: RwSignal<Vec<DocItem>>,
        wiring: HomeWiring,
        keys: crate::account::KeysSignals,
        created: RwSignal<Vec<DocType>>,
        files: RwSignal<u32>,
    }

    impl Mounted {
        fn sent(&self) -> Vec<LogicCommand> {
            self.rx.try_iter().collect()
        }

        fn row(&self, name: &str) -> web_sys::Element {
            let rows = self.root.query_selector_all(".ambre-home-row").unwrap();
            (0..rows.length())
                .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
                .find(|r| {
                    r.query_selector(".ambre-home-name")
                        .unwrap()
                        .and_then(|n| n.text_content())
                        .is_some_and(|t| t == name)
                })
                .unwrap_or_else(|| panic!("no row named {name}"))
        }

        fn query(&self, text: &str) {
            let field: web_sys::HtmlInputElement = one(&self.root, ".ambre-home-search-input")
                .dyn_into()
                .unwrap();
            field.set_value(text);
            field
                .dispatch_event(&web_sys::Event::new("input").unwrap())
                .unwrap();
        }
    }

    /// The home of a session that holds `docs`, its listing `listed`.
    fn mount(docs: Vec<DocItem>, listed: Listing) -> Mounted {
        let (tx, rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<64>());
        let docs = RwSignal::new(docs);
        let wiring = HomeWiring::detached();
        wiring.state.listed.set(listed);
        let keys = crate::account::KeysSignals::new();
        let created = RwSignal::new(Vec::new());
        let files = RwSignal::new(0_u32);
        let toasts = Toasts::new();
        let props = HomeProps {
            docs,
            username: RwSignal::new(Some(
                Validated::<ambre_core::DisplayName>::parse("Ada".to_owned()).unwrap(),
            )),
            booted: DocType::Prose,
            toasts,
            keys,
            wiring,
            open_file: Callback::new(move |()| files.update(|n| *n += 1)),
            create: Callback::new(move |kind| created.update(|v| v.push(kind))),
        };
        let root = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&root).unwrap();
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        let outbox = ShellOutbox::new(tx);
        let limits = wiring.state.limits;
        StoredValue::new_local(mount_to(target, move || {
            // The shell provides the limits to its avatar menu.
            provide_context(crate::shell::LimitsContext {
                limits,
                gone: RwSignal::new(None),
            });
            view! {
                <leptos_router::components::Router>
                    {home_view(props, outbox)}
                    <ambre_chrome::ToastHost toasts=toasts />
                </leptos_router::components::Router>
            }
        }));
        Mounted {
            root,
            rx,
            docs,
            wiring,
            keys,
            created,
            files,
        }
    }

    /// Three documents of the user, written an hour, two hours and forty
    /// days ago.
    fn three() -> Vec<DocItem> {
        vec![
            doc(
                Some("Old budget"),
                DocType::Prose,
                40 * 86_400_000,
                Role::Owner,
            ),
            doc(Some("Payroll"), DocType::Trame, 7_200_000, Role::Owner),
            doc(Some("Budget 2026"), DocType::Toile, 3_600_000, Role::Owner),
        ]
    }

    /// `CHROME-506`: the header shows the Ambre menu, the search field and
    /// the avatar menu, in that order, and no labelled button.
    #[wasm_bindgen_test]
    async fn the_header_holds_the_ambre_menu_the_search_and_the_avatar_menu() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let header = one(&home.root, ".ambre-home-top");
        let parts = header
            .query_selector_all(".ambre-brand, .ambre-home-search, .ambre-account-menu")
            .unwrap();
        let classes: Vec<String> = (0..parts.length())
            .filter_map(|i| parts.item(i)?.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.class_name())
            .collect();
        assert_eq!(classes.len(), 3, "{classes:?}");
        assert!(classes[0].contains("ambre-brand"), "{classes:?}");
        assert!(classes[1].contains("ambre-home-search"), "{classes:?}");
        assert!(classes[2].contains("ambre-account-menu"), "{classes:?}");
        // The menus show the mark and the avatar; every other control of
        // the header is an icon.
        assert_eq!(texts(&header, ".ambre-brand > button"), ["Ambre"]);
        for label in texts(&header, "button:not(.ambre-header-menu-button)") {
            assert!(label.is_empty(), "a labelled button in the header: {label}");
        }
        home.root.remove();
    }

    /// `CHROME-507`: the avatar menu offers the passphrase change and the
    /// sign-out. The one opens the passphrase form, the other ends the session.
    #[wasm_bindgen_test]
    async fn the_avatar_menu_offers_the_passphrase_change_and_the_sign_out() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        click(&one(
            &home.root,
            ".ambre-account-menu .ambre-header-menu-button",
        ));
        tick().await;
        click(&one(&home.root, ".ambre-change-passphrase"));
        tick().await;
        assert!(home.keys.has_form(), "the passphrase form is not open");
        click(&one(
            &home.root,
            ".ambre-account-menu .ambre-header-menu-button",
        ));
        tick().await;
        click(&one(&home.root, ".ambre-menu-sign-out"));
        tick().await;
        assert!(
            home.sent().iter().any(|c| matches!(
                c,
                LogicCommand::Rest {
                    cmd: RestCommand::Logout,
                    ..
                }
            )),
            "no sign-out sent"
        );
        home.root.remove();
    }

    /// `CHROME-508`: the Ambre menu lists Ambre home, New document, Open a
    /// file..., Keyboard shortcuts and Help, in that order. New document
    /// offers each creatable kind, and a pick creates it (`CHROME-038`).
    #[wasm_bindgen_test]
    async fn the_ambre_menu_lists_its_entries_in_order() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        click(&one(&home.root, ".ambre-brand .ambre-header-menu-button"));
        tick().await;
        assert_eq!(
            texts(
                &home.root,
                ".ambre-header-menu-list > [role=menuitem], .ambre-header-menu-list > .ambre-menu-sub > [role=menuitem]"
            ),
            [
                "Ambre home",
                "New document",
                "Open a file...",
                "Keyboard shortcuts",
                "Help"
            ]
        );
        click(&one(&home.root, ".ambre-menu-new"));
        tick().await;
        let rows = home.root.query_selector_all(".ambre-new-row").unwrap();
        let kinds: Vec<String> = (0..rows.length())
            .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.get_attribute("data-kind"))
            .collect();
        let creatable: Vec<&str> = DocType::creatable().iter().map(|k| k.name()).collect();
        assert_eq!(kinds, creatable);
        for (row, kind) in texts(&home.root, ".ambre-new-row")
            .iter()
            .zip(DocType::creatable())
        {
            assert!(row.contains(kind.generic_label()), "{row}");
        }
        click(&one(&home.root, ".ambre-new-row"));
        tick().await;
        assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
        home.root.remove();
    }

    /// `CHROME-509`: on the home, Ctrl+K moves the focus to the search field.
    #[wasm_bindgen_test]
    async fn ctrl_k_moves_the_focus_to_the_search_field() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        press(&document().body().unwrap(), "k", true, false);
        tick().await;
        let field = one(&home.root, ".ambre-home-search-input");
        assert_eq!(document().active_element(), Some(field));
        home.root.remove();
    }

    /// `CHROME-510`, `CHROME-038`: above the list, one control per creatable
    /// kind under its generic label, then a control that opens a file.
    #[wasm_bindgen_test]
    async fn the_creation_row_offers_each_kind_then_the_open_of_a_file() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let labels = texts(&home.root, ".ambre-home-create .ambre-home-create-btn");
        let creatable = DocType::creatable();
        assert_eq!(labels.len(), creatable.len() + 1, "{labels:?}");
        for (label, kind) in labels.iter().zip(creatable) {
            assert!(
                label.ends_with(&format!("New {}", kind.generic_label().to_lowercase())),
                "{label}"
            );
        }
        assert_eq!(labels.last().map(String::as_str), Some("Open a file..."));
        let buttons = home
            .root
            .query_selector_all(".ambre-home-create .ambre-home-create-btn")
            .unwrap();
        click(&buttons.item(1).unwrap().dyn_into().unwrap());
        click(
            &buttons
                .item(creatable.len() as u32)
                .unwrap()
                .dyn_into()
                .unwrap(),
        );
        tick().await;
        assert_eq!(home.created.get_untracked(), [creatable[1]]);
        assert_eq!(home.files.get_untracked(), 1);
        home.root.remove();
    }

    /// `CHROME-511`, `CHROME-512`, `CHROME-513`: the navigation offers every
    /// document and the documents shared with the user. The second lists the
    /// documents another member owns, each with the role of the user.
    #[wasm_bindgen_test]
    async fn the_navigation_offers_every_document_and_the_shared_ones() {
        let owner = Owner::new();
        owner.set();
        let bruno = Id::<User>::mint();
        let mut docs = three();
        docs.push(shared("Letter", Role::Editor, bruno));
        docs.push(shared("Checklist", Role::Viewer, bruno));
        let home = mount(docs, Listing::Arrived);
        tick().await;
        let nav = texts(
            &home.root,
            ".ambre-home-side .ambre-home-nav:not(.ambre-home-space):not(.ambre-home-nav-quiet)",
        );
        assert_eq!(nav, ["Documents5", "Shared with me2"]);
        assert_eq!(count(&home.root, ".ambre-home-row"), 5);
        let views = home
            .root
            .query_selector_all(".ambre-home-side button.ambre-home-nav")
            .unwrap();
        click(&views.item(1).unwrap().dyn_into().unwrap());
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-name"),
            ["Checklist", "Letter"]
        );
        assert_eq!(texts(&home.root, ".ambre-home-role"), ["Viewer", "Editor"]);
        assert_eq!(
            count(&home.root, ".ambre-home-create"),
            0,
            "a creation row in Shared with me"
        );
        home.root.remove();
    }

    /// `CHROME-538`, `CHROME-539`: a row of a document another member owns
    /// names its owner once the relay answers, and the home asks once per
    /// distinct owner.
    #[wasm_bindgen_test]
    async fn a_shared_row_names_its_owner_asked_once_per_owner() {
        let owner = Owner::new();
        owner.set();
        let (bruno, chloe) = (Id::<User>::mint(), Id::<User>::mint());
        let docs = vec![
            shared("Letter", Role::Editor, bruno),
            shared("Retro", Role::Editor, bruno),
            shared("Plan", Role::Viewer, chloe),
        ];
        let home = mount(docs, Listing::Arrived);
        tick().await;
        let asked = home
            .sent()
            .into_iter()
            .filter(|c| {
                matches!(
                    c,
                    LogicCommand::Rest {
                        cmd: RestCommand::ListDocumentMembers { .. },
                        ..
                    }
                )
            })
            .count();
        assert_eq!(asked, 2, "one request per distinct owner");
        home.docs
            .update(|list| list.push(shared("Notes", Role::Viewer, chloe)));
        tick().await;
        assert!(
            home.sent().is_empty(),
            "a later listing asks a known owner again"
        );

        home.wiring
            .state
            .owners
            .update(|o| o.learn(&owner_list(bruno, "Bruno Roux")));
        tick().await;
        let letter = home.row("Letter");
        assert_eq!(
            texts(&letter, ".ambre-home-owner"),
            ["Shared by Bruno Roux"]
        );
        let label = one(&letter, ".ambre-home-name")
            .get_attribute("aria-label")
            .unwrap();
        assert!(label.contains("shared by Bruno Roux"), "{label}");
        home.root.remove();
    }

    /// `CHROME-514`, `CHROME-515`: the name of a row is a link to the path of
    /// its document, and its accessible name reads the whole row.
    #[wasm_bindgen_test]
    async fn a_row_is_a_link_that_reads_its_whole_row() {
        let owner = Owner::new();
        owner.set();
        let mut team = doc(Some("Budget 2027"), DocType::Trame, 720_000, Role::Owner);
        team.member_count = Count::<Members>::new(4);
        let id = team.document_id;
        let home = mount(vec![team], Listing::Arrived);
        tick().await;
        let link = one(&home.row("Budget 2027"), "a.ambre-home-name");
        assert_eq!(
            link.get_attribute("href"),
            Some(crate::route::doc_path(DocType::Trame, id))
        );
        assert_eq!(
            link.get_attribute("aria-label").as_deref(),
            Some("Budget 2027, Spreadsheet, edited 12 min ago, shared with 3")
        );
        home.root.remove();
    }

    /// `CHROME-516`, `CHROME-517`: the menu of a row opens from its More
    /// control, a right click, a long press and Shift+F10 on the focused
    /// row. The row takes one stop of the Tab key: More takes none.
    #[wasm_bindgen_test]
    async fn the_row_menu_opens_four_ways_and_the_row_takes_one_tab_stop() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let row = home.row("Payroll");
        let more = one(&row, ".ambre-home-more");
        assert_eq!(more.get_attribute("tabindex").as_deref(), Some("-1"));
        assert_eq!(
            count(
                &row,
                "a[href]:not([tabindex='-1']), button:not([tabindex='-1'])"
            ),
            1
        );
        let menu_open = || count(&home.root, ".ambre-home-rowmenu[role=menu]") == 1;
        let close = || {
            home.root
                .query_selector(".ambre-home-menu-scrim")
                .unwrap()
                .map(|s| click(&s))
        };

        click(&more);
        tick().await;
        assert!(menu_open(), "More opens no menu");
        close();
        tick().await;
        assert!(!menu_open());

        let right = web_sys::PointerEvent::new_with_event_init_dict("contextmenu", &{
            let init = web_sys::PointerEventInit::new();
            init.set_bubbles(true);
            init.set_cancelable(true);
            init
        })
        .unwrap();
        one(&row, ".ambre-home-name")
            .dispatch_event(&right)
            .unwrap();
        tick().await;
        assert!(menu_open(), "a right click opens no menu");
        assert!(right.default_prevented(), "the browser menu shows too");
        close();
        tick().await;

        press(&one(&row, ".ambre-home-name"), "F10", false, true);
        tick().await;
        assert!(menu_open(), "Shift+F10 opens no menu");
        close();
        tick().await;

        let touch = web_sys::PointerEventInit::new();
        touch.set_pointer_type("touch");
        touch.set_bubbles(true);
        let down = web_sys::PointerEvent::new_with_event_init_dict("pointerdown", &touch).unwrap();
        one(&row, ".ambre-home-name").dispatch_event(&down).unwrap();
        sleep(LONG_PRESS.to_timer_i32() + 100).await;
        assert!(menu_open(), "a long press opens no menu");
        home.root.remove();
    }

    /// `CHROME-026`: the menu of a row takes the focus, and the keys drive
    /// it: End, a first letter, Enter to choose, Escape to close.
    #[wasm_bindgen_test]
    async fn the_row_menu_is_operable_by_keyboard_alone() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let name = one(&home.row("Payroll"), ".ambre-home-name");
        press(&name, "F10", false, true);
        tick().await;
        let menu = one(&home.root, ".ambre-home-rowmenu[role=menu]");
        let item = |class: &str| one(&menu, &format!(".{class}"));
        let focused = || document().active_element();
        assert_eq!(
            focused(),
            Some(item("ambre-home-open")),
            "the menu took the focus"
        );
        press(&menu, "End", false, false);
        assert_eq!(
            focused(),
            Some(item("ambre-home-delete")),
            "End jumped to the last"
        );
        press(&menu, "Home", false, false);
        press(&menu, "r", false, false);
        assert_eq!(
            focused(),
            Some(item("ambre-home-rename")),
            "the letter found Rename"
        );
        press(&menu, "Enter", false, false);
        tick().await;
        assert_eq!(
            count(&home.root, ".ambre-home-rowmenu"),
            0,
            "Enter left the menu open"
        );
        assert_eq!(
            count(&home.root, ".ambre-home-rename-field"),
            1,
            "Enter chose nothing"
        );

        press(
            &one(&home.row("Old budget"), ".ambre-home-name"),
            "F10",
            false,
            true,
        );
        tick().await;
        press(
            &one(&home.root, ".ambre-home-rowmenu"),
            "Escape",
            false,
            false,
        );
        tick().await;
        assert_eq!(
            count(&home.root, ".ambre-home-rowmenu"),
            0,
            "Escape left the menu open"
        );
        home.root.remove();
    }

    /// `CHROME-518`: the menu of a row offers Delete to the owner alone, and
    /// Rename to the owner and an editor alone.
    #[wasm_bindgen_test]
    async fn the_row_menu_offers_what_the_role_allows() {
        let owner = Owner::new();
        owner.set();
        let someone = Id::<User>::mint();
        let docs = vec![
            doc(Some("Mine"), DocType::Prose, 1_000, Role::Owner),
            shared("Edited", Role::Editor, someone),
            shared("Viewed", Role::Viewer, someone),
        ];
        let home = mount(docs, Listing::Arrived);
        tick().await;
        for (name, expected) in [("Mine", (1, 1)), ("Edited", (1, 0)), ("Viewed", (0, 0))] {
            click(&one(&home.row(name), ".ambre-home-more"));
            tick().await;
            assert_eq!(
                (
                    count(&home.root, ".ambre-home-rowmenu .ambre-home-rename"),
                    count(&home.root, ".ambre-home-rowmenu .ambre-home-delete")
                ),
                expected,
                "{name}"
            );
        }
        home.root.remove();
    }

    /// `CHROME-540`: the menu of a row offers Leave to a member who does not
    /// own its document, and to the owner never. Leave asks first, in a modal
    /// that names the document, and only its confirmation sends the departure
    /// to the Logic thread. Offline, Leave waits for the network.
    #[wasm_bindgen_test]
    async fn a_member_leaves_a_shared_document_from_its_row() {
        let owner = Owner::new();
        owner.set();
        let someone = Id::<User>::mint();
        let edited = shared("Edited", Role::Editor, someone);
        let left = edited.document_id;
        let docs = vec![
            doc(Some("Mine"), DocType::Prose, 1_000, Role::Owner),
            edited,
            shared("Viewed", Role::Viewer, someone),
        ];
        let home = mount(docs, Listing::Arrived);
        tick().await;
        let leave = || count(&home.root, ".ambre-home-rowmenu .ambre-home-leave");
        for (name, expected) in [("Mine", 0), ("Edited", 1), ("Viewed", 1)] {
            click(&one(&home.row(name), ".ambre-home-more"));
            tick().await;
            assert_eq!(leave(), expected, "{name}");
        }
        assert_eq!(
            texts(&home.root, ".ambre-home-menu-note"),
            ["You can view this document: an editor renames it."]
        );
        let departures = |sent: Vec<LogicCommand>| -> Vec<Id<Document>> {
            sent.into_iter()
                .filter_map(|c| match c {
                    LogicCommand::Rest {
                        cmd: RestCommand::LeaveDocument { document_id },
                        ..
                    } => Some(document_id),
                    _ => None,
                })
                .collect()
        };
        let dialogs = home
            .root
            .query_selector_all("dialog.ambre-confirm-dialog")
            .unwrap();
        let dialog: web_sys::HtmlDialogElement = (0..dialogs.length())
            .filter_map(|i| {
                dialogs
                    .item(i)?
                    .dyn_into::<web_sys::HtmlDialogElement>()
                    .ok()
            })
            .find(|d| {
                d.text_content()
                    .is_some_and(|t| t.contains("Only an owner can invite you back."))
            })
            .expect("the leave confirmation is mounted");
        let ask = || async {
            click(&one(&home.row("Edited"), ".ambre-home-more"));
            tick().await;
            click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-leave"));
            tick().await;
        };

        ask().await;
        assert!(dialog.open(), "Leave opens no confirmation");
        assert_eq!(
            one(&dialog, "h3").text_content().as_deref(),
            Some("Edited"),
            "the confirmation names the document"
        );
        assert!(
            departures(home.sent()).is_empty(),
            "Leave sent before the confirmation"
        );
        click(&one(&dialog, ".ambre-btn-secondary"));
        tick().await;
        assert!(!dialog.open(), "Cancel leaves the confirmation open");
        assert!(
            departures(home.sent()).is_empty(),
            "Cancel sent the departure"
        );

        ask().await;
        assert_eq!(
            one(&dialog, ".ambre-btn-danger").text_content().as_deref(),
            Some("Leave document")
        );
        click(&one(&dialog, ".ambre-btn-danger"));
        tick().await;
        assert!(!dialog.open());
        assert_eq!(
            departures(home.sent()),
            [left],
            "one departure, of that document"
        );

        web_sys::window()
            .unwrap()
            .dispatch_event(&web_sys::Event::new("offline").unwrap())
            .unwrap();
        tick().await;
        click(&one(&home.row("Edited"), ".ambre-home-more"));
        tick().await;
        assert!(one(&home.root, ".ambre-home-rowmenu .ambre-home-leave").has_attribute("disabled"));
        assert_eq!(
            texts(&home.root, ".ambre-home-menu-note"),
            ["Offline: a rename, a delete and a leave wait for the network."]
        );
        web_sys::window()
            .unwrap()
            .dispatch_event(&web_sys::Event::new("online").unwrap())
            .unwrap();
        tick().await;
        home.root.remove();
    }

    /// `CHROME-041`: a delete waits for a confirmation that names the
    /// document, and only the confirmation dispatches.
    #[wasm_bindgen_test]
    async fn a_delete_waits_for_the_confirmation_on_the_name() {
        let owner = Owner::new();
        owner.set();
        let pending = RwSignal::new(None::<(Id<Document>, ComposedName)>);
        let confirmed = RwSignal::new(Vec::<Id<Document>>::new());
        let on_confirm = Callback::new(move |id| confirmed.update(|v| v.push(id)));
        let root = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&root).unwrap();
        let target: web_sys::HtmlElement = root.clone().dyn_into().unwrap();
        StoredValue::new_local(mount_to(target, move || {
            view! { <DeleteConfirm pending=pending on_confirm=on_confirm /> }
        }));
        let dialog: web_sys::HtmlDialogElement = one(&root, "dialog").dyn_into().unwrap();
        let id = Id::<Document>::mint();
        let payroll = || {
            ComposedName::or_placeholder(Some(
                &Validated::<ambre_core::Name>::parse("Payroll").unwrap(),
            ))
        };
        pending.set(Some((id, payroll())));
        leptos::task::tick().await;
        assert!(dialog.open(), "a delete opens the confirmation");
        let text = dialog.text_content().unwrap_or_default();
        assert!(text.contains("\"Payroll\""), "it names the target: {text}");
        assert!(
            confirmed.get_untracked().is_empty(),
            "nothing dispatched yet"
        );
        click(&one(&root, ".ambre-btn-secondary"));
        tick().await;
        assert!(!dialog.open(), "cancel closes it");
        assert!(
            confirmed.get_untracked().is_empty(),
            "cancel dispatches nothing"
        );
        pending.set(Some((id, payroll())));
        leptos::task::tick().await;
        click(&one(&root, ".ambre-btn-danger"));
        tick().await;
        assert_eq!(
            confirmed.get_untracked(),
            vec![id],
            "the confirmation dispatches"
        );
        root.remove();
    }

    /// `CHROME-036`, `CHROME-079`: a row shows the decrypted name, and an
    /// unnamed document the placeholder, never an identifier or its kind.
    #[wasm_bindgen_test]
    async fn a_row_shows_the_name_or_the_placeholder() {
        let owner = Owner::new();
        owner.set();
        let docs = vec![
            doc(Some("Budget 2026"), DocType::Trame, 1_000, Role::Owner),
            doc(None, DocType::Trame, 2_000, Role::Owner),
        ];
        let home = mount(docs, Listing::Arrived);
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-name"),
            ["Budget 2026", "Untitled"]
        );
        assert_eq!(
            count(&home.root, ".ambre-home-name .ambre-home-untitled"),
            1
        );
        for &kind in DocType::creatable() {
            assert_ne!("Untitled", kind.generic_label(), "never the kind's word");
        }
        home.root.remove();
    }

    /// `SYNC-178`: a rename past the name cap is refused with a toast, sends
    /// nothing and leaves the field open. Shortened, it goes.
    #[wasm_bindgen_test]
    async fn a_rename_past_the_cap_is_refused_and_a_short_one_goes() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let _ = home.sent();
        click(&one(&home.row("Payroll"), ".ambre-home-more"));
        tick().await;
        click(&one(&home.root, ".ambre-home-rowmenu .ambre-home-rename"));
        tick().await;
        let field: web_sys::HtmlInputElement = one(&home.root, ".ambre-home-rename-field")
            .dyn_into()
            .unwrap();
        field.set_value(&"a".repeat(ambre_core::NAME_MAX_CHARS + 1));
        press(&field, "Enter", false, false);
        tick().await;
        assert!(home.sent().is_empty(), "nothing leaves");
        let toast = texts(&home.root, ".ambre-toast").concat();
        assert!(toast.contains(ambre_core::NAME_TOO_LONG), "{toast}");
        assert_eq!(
            count(&home.root, ".ambre-home-rename-field"),
            1,
            "the field stays open"
        );
        field.set_value("Salaries");
        press(&field, "Enter", false, false);
        tick().await;
        assert!(matches!(
            home.sent().as_slice(),
            [LogicCommand::Rest { cmd: RestCommand::RenameDocument { name, .. }, .. }]
                if name.as_str() == "Salaries"
        ));
        home.root.remove();
    }

    /// `CHROME-118`, `CHROME-119`, `CHROME-120`, `CHROME-122`, `CHROME-124`,
    /// `CHROME-521`, `CHROME-522`. The list shows its bands under their
    /// headings. A query keeps the names that contain it in those bands, each
    /// with its match marked. A query that answers nothing says so, and says
    /// that the search reads the names alone. No keystroke leaves the page.
    #[wasm_bindgen_test]
    async fn a_search_filters_the_bands_marks_the_match_and_sends_nothing() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let _ = home.sent();
        assert_eq!(texts(&home.root, ".ambre-home-band"), ["Past day", "Older"]);
        assert_eq!(
            texts(&home.root, ".ambre-home-name"),
            ["Budget 2026", "Payroll", "Old budget"]
        );
        home.query("BUDGET");
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-name"),
            ["Budget 2026", "Old budget"]
        );
        assert_eq!(texts(&home.root, ".ambre-home-band"), ["Past day", "Older"]);
        assert_eq!(
            texts(&home.root, ".ambre-home-name mark"),
            ["Budget", "budget"]
        );
        home.query("roadmap");
        tick().await;
        assert!(texts(&home.root, ".ambre-home-name").is_empty());
        let nores = texts(&home.root, ".ambre-home-nores").concat();
        assert!(
            nores.contains("No document name contains \"roadmap\"."),
            "{nores}"
        );
        assert!(
            nores.contains("The search reads the names alone."),
            "{nores}"
        );
        assert!(
            !nores.contains("Create your first document"),
            "the invitation of an empty list"
        );
        assert!(home.sent().is_empty(), "a search sends nothing");
        home.root.remove();
    }

    /// `CHROME-123`, `CHROME-125`: the search field carries an accessible name
    /// inside a search landmark, the count a query lists is announced, and
    /// Escape empties the query.
    #[wasm_bindgen_test]
    async fn the_search_field_is_named_announces_its_count_and_clears_on_escape() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let field = one(&home.root, ".ambre-home-search-input");
        assert_eq!(
            field.get_attribute("aria-label").as_deref(),
            Some("Search documents")
        );
        assert_eq!(
            field
                .closest("[role=search]")
                .unwrap()
                .map(|l| l.class_name())
                .as_deref(),
            Some("ambre-home-search")
        );
        let status = one(&home.root, ".ambre-home-status[role=status]");
        assert_eq!(status.text_content().as_deref(), Some(""));
        home.query("budget");
        tick().await;
        assert_eq!(status.text_content().as_deref(), Some("2 documents"));
        home.query("payroll");
        tick().await;
        assert_eq!(status.text_content().as_deref(), Some("1 document"));
        press(&field, "Escape", false, false);
        tick().await;
        assert_eq!(
            field
                .dyn_ref::<web_sys::HtmlInputElement>()
                .unwrap()
                .value(),
            ""
        );
        assert_eq!(count(&home.root, ".ambre-home-row"), 3);
        assert_eq!(status.text_content().as_deref(), Some(""));
        home.root.remove();
    }

    /// The clock of the page, in milliseconds.
    fn page_ms() -> f64 {
        web_sys::window().unwrap().performance().unwrap().now()
    }

    /// Wait for the next frame of the page: the callback the browser runs
    /// before it paints.
    async fn next_frame() {
        let next = js_sys::Promise::new(&mut |resolve, _| {
            web_sys::window()
                .unwrap()
                .request_animation_frame(&resolve)
                .unwrap();
        });
        wasm_bindgen_futures::JsFuture::from(next).await.unwrap();
    }

    /// `CHROME-580`, and the figure the home search row reads. A list of 2 000
    /// documents, the list of a member after a year (`ambre-spec-budgets.md`
    /// section 1). One key typed in the empty field updates the rows and their
    /// marks before the next frame paints. The test prints the time from the
    /// input to the layout of that frame. It asserts none: a time on a shared
    /// runner moves by tens of percent (`ambre-spec-testing.md` section 2).
    #[wasm_bindgen_test]
    async fn one_key_over_a_long_list_updates_it_before_the_next_frame() {
        const LISTED: u64 = 2000;
        const WORDS: [&str; 8] = [
            "Budget", "Roadmap", "Payroll", "Meeting", "Release", "Board", "Plan", "Review",
        ];
        let owner = Owner::new();
        owner.set();
        let kinds = DocType::creatable();
        let names: Vec<String> = (0..LISTED as usize)
            .map(|i| {
                let first = WORDS[i % WORDS.len()];
                let second = WORDS[i / WORDS.len() % WORDS.len()];
                format!("{first} {second} {i:04}")
            })
            .collect();
        // The relay lists by its last write, the most recent first: one write
        // every thirty minutes covers 41 days, so each band holds rows.
        let docs: Vec<DocItem> = names
            .iter()
            .zip(0..LISTED)
            .map(|(name, i)| {
                let kind = kinds[i as usize % kinds.len()];
                doc(Some(name), kind, (i + 1) * 1_800_000, Role::Owner)
            })
            .collect();
        let home = mount(docs, Listing::Arrived);
        tick().await;
        next_frame().await;
        assert_eq!(count(&home.root, ".ambre-home-row"), LISTED as u32);
        let _ = home.sent();
        let kept = names
            .iter()
            .filter(|n| n.to_lowercase().contains('e'))
            .count() as u32;
        assert!(kept > (LISTED / 2) as u32 && kept < LISTED as u32);

        let started = page_ms();
        home.query("e");
        next_frame().await;
        // Reading a size lays the page out, so the figure holds the layout of
        // the frame and not only the change of the nodes.
        let _ = home
            .root
            .dyn_ref::<web_sys::HtmlElement>()
            .unwrap()
            .offset_height();
        let elapsed = page_ms() - started;

        assert_eq!(count(&home.root, ".ambre-home-row"), kept);
        assert_eq!(count(&home.root, ".ambre-home-name mark"), kept);
        assert!(home.sent().is_empty(), "a search sends nothing");
        console_log!(
            "home search, one key over {LISTED} documents to the next frame: {elapsed:.1} ms"
        );
        home.root.remove();
    }

    /// `CHROME-523`: a query lists from every document, whichever view shows.
    #[wasm_bindgen_test]
    async fn a_query_lists_from_every_document_in_the_shared_view() {
        let owner = Owner::new();
        owner.set();
        let mut docs = three();
        docs.push(DocItem {
            updated_at: Some(Instant::<Relayed>::new(
                js_sys::Date::now() as u64 - 9_000_000,
            )),
            ..shared("Budget shared", Role::Viewer, Id::<User>::mint())
        });
        let home = mount(docs, Listing::Arrived);
        tick().await;
        let views = home
            .root
            .query_selector_all(".ambre-home-side button.ambre-home-nav")
            .unwrap();
        click(&views.item(1).unwrap().dyn_into().unwrap());
        tick().await;
        assert_eq!(texts(&home.root, ".ambre-home-name"), ["Budget shared"]);
        home.query("budget");
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-name"),
            ["Budget 2026", "Budget shared", "Old budget"]
        );
        home.root.remove();
    }

    /// `CHROME-519`: a home with no document shows each creatable kind with
    /// what it makes, and the open of a file. One line says what the relay
    /// cannot read.
    #[wasm_bindgen_test]
    async fn a_home_with_no_document_shows_the_kinds_the_file_and_the_guarantee() {
        let owner = Owner::new();
        owner.set();
        let home = mount(Vec::new(), Listing::Arrived);
        tick().await;
        let kinds = home.root.query_selector_all(".ambre-home-kind").unwrap();
        assert_eq!(kinds.length() as usize, DocType::creatable().len());
        for (i, &kind) in DocType::creatable().iter().enumerate() {
            let card: web_sys::Element = kinds.item(i as u32).unwrap().dyn_into().unwrap();
            assert_eq!(
                card.get_attribute("data-kind").as_deref(),
                Some(kind.as_str())
            );
            assert_eq!(texts(&card, "span:not(.ambre-home-tile)"), [purpose(kind)]);
            assert!(!purpose(kind).is_empty());
        }
        click(&one(&home.root, ".ambre-home-alt-file"));
        tick().await;
        assert_eq!(home.files.get_untracked(), 1);
        let zk = texts(&home.root, ".ambre-home-zk").concat();
        assert!(zk.contains("can read none of them"), "{zk}");
        assert_eq!(count(&home.root, ".ambre-home-row"), 0);
        home.root.remove();
    }

    /// `CHROME-520`: until the first listing arrives, the list shows
    /// placeholder rows, and the creation controls work.
    #[wasm_bindgen_test]
    async fn until_the_first_listing_placeholders_show_and_creation_works() {
        let owner = Owner::new();
        owner.set();
        let home = mount(Vec::new(), Listing::Waiting);
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-skel"), 7);
        assert_eq!(
            count(&home.root, ".ambre-home-kind"),
            0,
            "the first launch before the listing"
        );
        let status = texts(&home.root, ".ambre-home-status");
        assert_eq!(status, ["Loading your documents..."]);
        click(&one(
            &home.root,
            ".ambre-home-create .ambre-home-create-btn",
        ));
        tick().await;
        assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
        home.wiring.state.listed.set(Listing::Arrived);
        home.docs.set(three());
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-skel"), 0);
        assert_eq!(count(&home.root, ".ambre-home-row"), 3);
        home.root.remove();
    }

    /// `CHROME-587`: a first listing that failed shows a notice that names
    /// the failure and offers Retry, and no placeholder row. A listing that
    /// fails after one arrived keeps the list.
    #[wasm_bindgen_test]
    async fn a_failed_first_listing_shows_its_failure_and_retry_never_placeholders() {
        let owner = Owner::new();
        owner.set();
        let failure = ambre_core::ApiFailure::NoAnswer;
        let home = mount(Vec::new(), Listing::Waiting.failed(failure));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-skel"), 0);
        let alert = one(&home.root, ".ambre-home-list-failed[role=alert]");
        let shown = alert.text_content().unwrap_or_default();
        assert!(shown.contains("Your documents did not load"), "{shown}");
        assert!(
            shown.contains(&ambre_chrome::commands::failure::api(&failure)),
            "{shown}"
        );
        assert_eq!(count(&alert, ".ambre-home-retry"), 1);
        assert_eq!(texts(&home.root, ".ambre-home-status"), [""]);
        assert_eq!(
            Listing::Arrived.failed(failure),
            Listing::Arrived,
            "a list that arrived stays"
        );
        home.root.remove();
    }

    /// `CHROME-590`, `CHROME-591`: Retry asks the listing once, and nothing
    /// else, then shows the placeholder rows until the listing answers. The
    /// creation row stays usable throughout.
    #[wasm_bindgen_test]
    async fn retry_asks_the_listing_alone_and_waits_on_placeholders() {
        let owner = Owner::new();
        owner.set();
        let home = mount(
            Vec::new(),
            Listing::Failed(ambre_core::ApiFailure::NoAnswer),
        );
        tick().await;
        let _ = home.sent();
        click(&one(&home.root, ".ambre-home-retry"));
        tick().await;
        let sent = home.sent();
        assert!(
            matches!(
                sent.as_slice(),
                [LogicCommand::Rest {
                    cmd: RestCommand::ListDocuments,
                    ..
                }]
            ),
            "{} commands",
            sent.len()
        );
        assert_eq!(home.wiring.state.listed.get_untracked(), Listing::Waiting);
        assert_eq!(count(&home.root, ".ambre-home-skel"), 7);
        assert_eq!(count(&home.root, ".ambre-home-list-failed"), 0);
        click(&one(
            &home.root,
            ".ambre-home-create .ambre-home-create-btn",
        ));
        tick().await;
        assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
        home.root.remove();
    }

    /// `CHROME-588`: a listing that dropped an entry shows every other
    /// document, under a notice that names each dropped entry by its
    /// document. A listing that dropped none shows no notice.
    #[wasm_bindgen_test]
    async fn an_unreadable_entry_is_named_while_the_others_show() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        let dropped = Id::<Document>::mint();
        home.wiring
            .state
            .unreadable
            .set(unreadable_names(&[Some(dropped), None]));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-row"), 3);
        let notice = one(&home.root, ".ambre-home-unreadable");
        let shown = notice.text_content().unwrap_or_default();
        assert!(
            shown.contains("Unreadable, left out of the list:"),
            "{shown}"
        );
        assert!(shown.contains(&dropped.to_string()), "{shown}");
        assert!(shown.contains("(no id)"), "{shown}");
        home.wiring.state.unreadable.set(unreadable_names(&[]));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-unreadable"), 0);
        home.root.remove();
    }

    /// `CHROME-535`: the list holds a row for each document it lists, the
    /// rows off screen included.
    #[wasm_bindgen_test]
    async fn every_listed_document_has_a_row_in_the_page() {
        let owner = Owner::new();
        owner.set();
        let docs: Vec<DocItem> = (0..300_u64)
            .map(|i| {
                doc(
                    Some(&format!("Doc {i}")),
                    DocType::Prose,
                    i * 600_000,
                    Role::Owner,
                )
            })
            .collect();
        let home = mount(docs, Listing::Arrived);
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-row"), 300);
        home.root.remove();
    }

    /// `CHROME-526`: on a phone, the creation button over the tab bar opens a
    /// sheet of the creatable kinds and of the open of a file.
    #[wasm_bindgen_test]
    async fn the_creation_button_opens_a_sheet_of_the_kinds_and_the_file() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        tick().await;
        let sheet = one(&home.root, "dialog.ambre-home-sheet");
        let dialog: web_sys::HtmlDialogElement = sheet.clone().dyn_into().unwrap();
        assert!(!dialog.open(), "the sheet shows before the press");
        assert_eq!(dialog.get_attribute("aria-label").as_deref(), Some("New"));
        click(&one(&home.root, ".ambre-home-fab"));
        tick().await;
        assert!(dialog.open(), "the button opens no sheet");
        let kinds: Vec<String> = DocType::creatable()
            .iter()
            .map(|k| k.as_str().to_owned())
            .collect();
        let shown: Vec<String> = {
            let nodes = sheet.query_selector_all(".ambre-home-sheet-kind").unwrap();
            (0..nodes.length())
                .filter_map(|i| nodes.item(i)?.dyn_into::<web_sys::Element>().ok())
                .filter_map(|e| e.get_attribute("data-kind"))
                .collect()
        };
        assert_eq!(shown, kinds);
        assert_eq!(count(&sheet, ".ambre-home-sheet-file"), 1);
        click(&one(&sheet, ".ambre-home-sheet-kind"));
        tick().await;
        assert_eq!(home.created.get_untracked(), [DocType::creatable()[0]]);
        assert!(!dialog.open(), "the sheet stays open");
        home.root.remove();
    }

    /// A space of the user and one of its channels, as the relay lists them.
    fn one_space() -> (Id<Space>, Id<Channel>, ambre_murmure::message::UiEvent) {
        let space = Id::<Space>::mint();
        let channel = Id::<Channel>::mint();
        let listing = ambre_murmure::message::UiEvent::MemberChannels {
            channels: vec![MemberChannel {
                channel_id: channel,
                place: ChannelPlace::Public(space),
            }],
            spaces: vec![space, Id::<Space>::mint()],
            names: Vec::new(),
            peers: Vec::new(),
        };
        (space, channel, listing)
    }

    /// `CHROME-524`, `CHROME-541`, `CHROME-542`, `CHROME-543`: the navigation
    /// lists the spaces of the user under Murmure, each a link to Murmure on
    /// that space. A space shows one dot, with no count, once the activity
    /// answer holds something past the read cursor of one of its channels.
    /// The mark reads that answer alone: it opens no document.
    #[wasm_bindgen_test]
    async fn a_space_links_to_murmure_and_shows_one_dot_from_the_activity_answer() {
        let owner = Owner::new();
        owner.set();
        let home = mount(three(), Listing::Arrived);
        let murmure = home.wiring.murmure;
        let (space, channel, listing) = one_space();
        let _ = murmure.absorb(&listing);
        tick().await;
        let spaces = home
            .root
            .query_selector_all(".ambre-home-side .ambre-home-space")
            .unwrap();
        assert_eq!(spaces.length(), 2, "the spaces of the user");
        let first: web_sys::Element = spaces.item(0).unwrap().dyn_into().unwrap();
        assert_eq!(
            first.get_attribute("href"),
            Some(crate::route::doc_path(
                DocType::Murmure,
                space.document_id()
            ))
        );
        assert_eq!(
            count(&home.root, ".ambre-home-udot"),
            0,
            "a dot before the answer"
        );

        let answer = ambre_murmure::message::UiEvent::ChannelActivity {
            channels: vec![ChannelActivity {
                channel_id: channel,
                active: ambre_bus::Activity::Active,
                unread: Some(Count::<Unread>::new(7)),
                mentions: None,
            }],
        };
        let asked = murmure.absorb(&answer);
        tick().await;
        assert!(asked.is_empty(), "the mark asked for {asked:?}");
        let dots = home
            .root
            .query_selector_all(".ambre-home-side .ambre-home-udot")
            .unwrap();
        assert_eq!(dots.length(), 1, "one dot on the space of the channel");
        let marked = one(&home.root, ".ambre-home-side .ambre-home-unread");
        assert_eq!(marked.get_attribute("href"), first.get_attribute("href"));
        assert!(
            !marked.text_content().unwrap_or_default().contains('7'),
            "a count"
        );
        assert_eq!(dots.item(0).unwrap().text_content().as_deref(), Some(""));
        home.root.remove();
    }

    /// `CHROME-586`, then `CHROME-531`, `CHROME-584`, `CHROME-532`,
    /// `CHROME-484`, `CHROME-488`, `CHROME-533` and `CHROME-585`. With no
    /// limit the home shows no space, no expiry and no notice.
    ///
    /// Under a cap and a retention, the foot gives the space, its meter and
    /// the rule. The
    /// avatar menu gives the same space. Each row gives its expiry. One line
    /// names each document inside the window. Past the cap, the foot turns
    /// to the danger colour, and one line says a change stays on this device.
    #[wasm_bindgen_test]
    async fn the_home_shows_the_limits_the_relay_answers_and_none_without() {
        let owner = Owner::new();
        owner.set();
        let now = js_sys::Date::now() as u64;
        let day = 86_400_000_u64;
        let mut docs = three();
        docs[1].expires_at = Some(Instant::<Relayed>::new(now + 3 * day - 60_000));
        docs[2].expires_at = Some(Instant::<Relayed>::new(now + 20 * day));
        let home = mount(docs, Listing::Arrived);
        tick().await;
        for none in [
            ".ambre-home-foot",
            ".ambre-home-chip",
            ".ambre-home-notice-soon",
            ".ambre-home-notice-full",
            ".ambre-home-pfoot",
        ] {
            assert_eq!(count(&home.root, none), 0, "{none} with no limit");
        }

        let space = |stored: u64| ambre_bus::StorageUse {
            cap: Count::<ambre_core::Octets>::new(200_000_000),
            stored: Count::<ambre_core::Octets>::new(stored),
        };
        home.wiring.state.limits.set(ambre_bus::InstanceLimits {
            cap: Some(space(38_000_000)),
            retention: Some(ambre_core::TimeSpan::<ambre_core::Sec>::new(30 * 86_400)),
        });
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-foot > div"),
            [
                "Storage: 38\u{a0}MB of 200\u{a0}MB used",
                "",
                "162\u{a0}MB left.",
                "This instance deletes a document 30 days after its creation."
            ]
        );
        let meter = one(&home.root, ".ambre-home-foot [role=meter]");
        assert_eq!(meter.get_attribute("aria-valuenow").as_deref(), Some("38"));
        assert_eq!(meter.get_attribute("aria-valuemax").as_deref(), Some("200"));
        assert_eq!(
            texts(&home.row("Payroll"), ".ambre-home-chip"),
            ["Deleted in 3 days"]
        );
        assert_eq!(count(&home.row("Payroll"), ".ambre-home-chip-soon"), 1);
        let kept = texts(&home.row("Budget 2026"), ".ambre-home-chip");
        assert!(kept[0].starts_with("Kept until "), "{kept:?}");
        assert_eq!(count(&home.row("Old budget"), ".ambre-home-chip"), 0);
        assert_eq!(
            texts(&home.root, ".ambre-home-notice-soon > div"),
            [
                "Deleted within 7 days: Payroll (3 days). Export a document from its Ambre menu to keep a copy."
            ]
        );
        click(&one(
            &home.root,
            ".ambre-account-menu .ambre-header-menu-button",
        ));
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-menu-who + hr + .ambre-menu-space"),
            ["Storage: 38\u{a0}MB of 200\u{a0}MB used, 162\u{a0}MB left"]
        );

        home.wiring
            .state
            .limits
            .update(|l| l.cap = Some(space(200_000_000)));
        tick().await;
        assert_eq!(
            count(&home.root, ".ambre-home-foot.ambre-home-foot-full"),
            1
        );
        assert_eq!(
            count(&home.root, ".ambre-menu-space.ambre-menu-space-full"),
            1
        );
        let full = texts(&home.root, ".ambre-home-notice-full > div");
        assert!(
            full[0].starts_with("Storage full: your account uses 200\u{a0}MB of 200\u{a0}MB."),
            "{full:?}"
        );
        home.root.remove();
    }

    /// `CHROME-577`, `CHROME-578`. While the browser reports no network, the
    /// header shows the offline state. The menu of a row then shows Rename and
    /// Delete unavailable, and says that they wait for the network.
    #[wasm_bindgen_test]
    async fn offline_the_header_says_so_and_a_rename_or_a_delete_waits() {
        let owner = Owner::new();
        owner.set();
        let docs = three();
        let held = docs
            .iter()
            .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
            .unwrap()
            .document_id;
        let home = mount(docs, Listing::Arrived);
        // This device holds a copy of Payroll, so its row opens offline
        // (`CHROME-529`).
        home.wiring.state.copies.set([held].into_iter().collect());
        tick().await;
        let window = web_sys::window().unwrap();
        window
            .dispatch_event(&web_sys::Event::new("offline").unwrap())
            .unwrap();
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-top .ambre-home-offline"),
            ["Offline"]
        );
        click(&one(&home.row("Payroll"), ".ambre-home-more"));
        tick().await;
        for entry in [".ambre-home-rename", ".ambre-home-delete"] {
            assert!(
                one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled")
            );
        }
        assert!(!one(&home.root, ".ambre-home-rowmenu .ambre-home-open").has_attribute("disabled"));
        assert_eq!(
            texts(&home.root, ".ambre-home-menu-note"),
            ["Offline: a rename, a delete and a leave wait for the network."]
        );
        window
            .dispatch_event(&web_sys::Event::new("online").unwrap())
            .unwrap();
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
        home.root.remove();
    }

    /// `CHROME-528`, `CHROME-530`. While the link of the session is down,
    /// the header and the notice show the offline state, though the browser
    /// reports a network. The menu of a row then shows Rename and Delete
    /// unavailable, and says that they wait for the network. Before the first
    /// report, and once the link is back, the home shows none of it.
    #[wasm_bindgen_test]
    async fn a_link_down_shows_the_offline_state_and_a_rename_or_a_delete_waits() {
        let owner = Owner::new();
        owner.set();
        let docs = three();
        let held = docs
            .iter()
            .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
            .unwrap()
            .document_id;
        let home = mount(docs, Listing::Arrived);
        // This device holds a copy of Payroll, so its row opens offline
        // (`CHROME-529`).
        home.wiring.state.copies.set([held].into_iter().collect());
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
        home.wiring.state.relay.set(Some(LinkState::Connected));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);

        home.wiring.state.relay.set(Some(LinkState::Disconnected));
        tick().await;
        assert_eq!(
            texts(&home.root, ".ambre-home-top .ambre-home-offline"),
            ["Offline"]
        );
        assert_eq!(count(&home.root, ".ambre-home-notice-off"), 1);
        click(&one(&home.row("Payroll"), ".ambre-home-more"));
        tick().await;
        for entry in [".ambre-home-rename", ".ambre-home-delete"] {
            assert!(
                one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled")
            );
        }
        assert!(!one(&home.root, ".ambre-home-rowmenu .ambre-home-open").has_attribute("disabled"));
        assert_eq!(
            texts(&home.root, ".ambre-home-menu-note"),
            ["Offline: a rename, a delete and a leave wait for the network."]
        );

        home.wiring.state.relay.set(Some(LinkState::Connected));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-top .ambre-home-offline"), 0);
        assert_eq!(count(&home.root, ".ambre-home-notice-off"), 0);
        home.root.remove();
    }

    /// `CHROME-529`. Given a link down, a row whose document this device
    /// holds no copy of says that it needs the network. Its text and its
    /// accessible name say it, and a press on its name opens nothing. Its
    /// menu holds both opens unavailable. A row this device holds keeps its
    /// last write. Once the link is back, no row needs
    /// the network.
    #[wasm_bindgen_test]
    async fn with_the_link_down_a_row_with_no_copy_needs_the_network_and_opens_nothing() {
        let owner = Owner::new();
        owner.set();
        let docs = three();
        let held = docs
            .iter()
            .find(|d| d.name.as_ref().is_some_and(|n| n.as_str() == "Payroll"))
            .unwrap()
            .document_id;
        let home = mount(docs, Listing::Arrived);
        home.wiring.state.copies.set([held].into_iter().collect());
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-away"), 0, "the link is up");

        home.wiring.state.relay.set(Some(LinkState::Disconnected));
        tick().await;
        let away = home.row("Old budget");
        assert!(away.class_list().contains("ambre-home-away"));
        assert_eq!(texts(&away, ".ambre-home-edited"), ["Needs the network"]);
        let name = one(&away, ".ambre-home-name");
        assert!(
            name.get_attribute("aria-label")
                .unwrap_or_default()
                .ends_with(", needs the network"),
            "{:?}",
            name.get_attribute("aria-label")
        );
        let kept = home.row("Payroll");
        assert!(!kept.class_list().contains("ambre-home-away"));
        assert_ne!(texts(&kept, ".ambre-home-edited"), ["Needs the network"]);

        let location = web_sys::window().unwrap().location();
        let before = location.pathname().unwrap();
        let press = web_sys::PointerEventInit::new();
        press.set_bubbles(true);
        press.set_cancelable(true);
        let event = web_sys::PointerEvent::new_with_event_init_dict("click", &press).unwrap();
        let followed = name.dispatch_event(&event).unwrap();
        tick().await;
        assert!(!followed, "the browser followed the link");
        assert_eq!(
            location.pathname().unwrap(),
            before,
            "the press opened the document"
        );

        // Its menu holds both opens unavailable, under the note of the
        // network.
        click(&one(&away, ".ambre-home-more"));
        tick().await;
        for entry in [".ambre-home-open", ".ambre-home-open-tab"] {
            assert!(
                one(&home.root, &format!(".ambre-home-rowmenu {entry}")).has_attribute("disabled"),
                "{entry} stays live"
            );
        }
        assert_eq!(
            texts(&home.root, ".ambre-home-menu-note"),
            ["Offline: a rename, a delete and a leave wait for the network."]
        );

        home.wiring.state.relay.set(Some(LinkState::Connected));
        tick().await;
        assert_eq!(count(&home.root, ".ambre-home-away"), 0);
        home.root.remove();
    }

    // -- The stylesheet, in a frame of a set width and theme -----------------

    const STYLES: &str = include_str!("../styles.css");

    /// The home mounted in a frame `width` pixels wide, in `theme`.
    struct Frame {
        frame: web_sys::HtmlIFrameElement,
        inner: web_sys::Document,
        _handle: Box<dyn std::any::Any>,
    }

    impl Frame {
        async fn new(width: u32, theme: ambre_canvas::Theme, docs: Vec<DocItem>) -> Self {
            let frame: web_sys::HtmlIFrameElement = document()
                .create_element("iframe")
                .unwrap()
                .dyn_into()
                .unwrap();
            frame
                .set_attribute("style", &format!("width:{width}px;height:700px;border:0"))
                .unwrap();
            document().body().unwrap().append_child(&frame).unwrap();
            let inner = frame.content_document().unwrap();
            for css in [ambre_canvas::theme::THEME_CSS, STYLES] {
                let sheet = inner.create_element("style").unwrap();
                sheet.set_text_content(Some(css));
                inner.head().unwrap().append_child(&sheet).unwrap();
            }
            let fill = inner.create_element("style").unwrap();
            fill.set_text_content(Some("html,body{margin:0;height:100%}"));
            inner.head().unwrap().append_child(&fill).unwrap();
            if theme == ambre_canvas::Theme::Dark {
                inner
                    .document_element()
                    .unwrap()
                    .set_attribute("data-theme", "dark")
                    .unwrap();
            }
            let (tx, _rx) = ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<64>());
            let props = HomeProps {
                docs: RwSignal::new(docs),
                username: RwSignal::new(None),
                booted: DocType::Prose,
                toasts: Toasts::new(),
                keys: crate::account::KeysSignals::new(),
                wiring: {
                    let wiring = HomeWiring::detached();
                    wiring.state.listed.set(Listing::Arrived);
                    wiring
                },
                open_file: Callback::new(|()| {}),
                create: Callback::new(|_| {}),
            };
            let outbox = ShellOutbox::new(tx);
            let handle = mount_to(inner.body().unwrap(), move || {
                view! {
                    <leptos_router::components::Router>
                        {home_view(props, outbox)}
                    </leptos_router::components::Router>
                }
            });
            tick().await;
            Self {
                frame,
                inner,
                _handle: Box::new(handle),
            }
        }

        fn find(&self, selector: &str) -> web_sys::Element {
            self.inner
                .query_selector(selector)
                .unwrap()
                .unwrap_or_else(|| panic!("no `{selector}` in the frame"))
        }

        fn style(&self, selector: &str, property: &str) -> String {
            self.inner
                .default_view()
                .unwrap()
                .get_computed_style(&self.find(selector))
                .unwrap()
                .unwrap()
                .get_property_value(property)
                .unwrap()
        }

        fn rect(&self, selector: &str) -> web_sys::DomRect {
            self.find(selector).get_bounding_client_rect()
        }
    }

    impl Drop for Frame {
        fn drop(&mut self) {
            self.frame.remove();
        }
    }

    /// The colour a computed `rgb(r, g, b)` names, or the `color(srgb r g b)`
    /// a `color-mix` computes to.
    fn rgb(css: &str) -> ambre_core::Rgb {
        if let Some(srgb) = css.strip_prefix("color(srgb ") {
            let channels: Vec<u8> = srgb
                .trim_end_matches(')')
                .split_whitespace()
                .take(3)
                .map(|c| {
                    (c.parse::<f64>()
                        .unwrap_or_else(|_| panic!("not a colour: {css}"))
                        * 255.0)
                        .round() as u8
                })
                .collect();
            return ambre_core::Rgb::from_channels(channels[0], channels[1], channels[2]);
        }
        let channels: Vec<u8> = css
            .trim_start_matches("rgba(")
            .trim_start_matches("rgb(")
            .trim_end_matches(')')
            .split(',')
            .take(3)
            .map(|c| {
                c.trim()
                    .parse()
                    .unwrap_or_else(|_| panic!("not a colour: {css}"))
            })
            .collect();
        ambre_core::Rgb::from_channels(channels[0], channels[1], channels[2])
    }

    /// A shared and an unnamed document, so every kind of row text shows.
    fn every_text() -> Vec<DocItem> {
        let mut docs = three();
        docs.push(doc(None, DocType::Trame, 5_000, Role::Owner));
        docs.push(shared("Letter", Role::Editor, Id::<User>::mint()));
        docs
    }

    /// `CHROME-525`, `CHROME-527`. On a phone, a tab bar on the bottom edge
    /// holds the documents, the shared documents and Murmure. A row takes two
    /// lines, the name then the rest. A desktop shows the navigation column
    /// and no tab bar.
    #[wasm_bindgen_test]
    async fn a_phone_lays_out_a_tab_bar_and_rows_of_two_lines() {
        let owner = Owner::new();
        owner.set();
        let phone = Frame::new(390, ambre_canvas::Theme::Light, three()).await;
        assert_eq!(phone.style(".ambre-home-tabbar", "display"), "grid");
        assert_eq!(phone.style(".ambre-home-side", "display"), "none");
        let bar = phone.rect(".ambre-home-tabbar");
        let height = phone.inner.document_element().unwrap().client_height() as f64;
        assert!(
            (bar.bottom() - height).abs() < 1.0,
            "the bar sits at {} of {height}",
            bar.bottom()
        );
        let tabs: Vec<String> = {
            let nodes = phone
                .find(".ambre-home-tabbar")
                .query_selector_all("button")
                .unwrap();
            (0..nodes.length())
                .filter_map(|i| nodes.item(i)?.text_content())
                .map(|t| t.trim().to_owned())
                .collect()
        };
        assert_eq!(tabs, ["Documents", "Shared", "Murmure"]);
        let name = phone.rect(".ambre-home-row .ambre-home-name");
        let rest = phone.rect(".ambre-home-row .ambre-home-edited");
        assert!(
            rest.top() >= name.bottom() - 1.0,
            "one line: {} {}",
            rest.top(),
            name.bottom()
        );
        assert_eq!(phone.style(".ambre-home-fab", "display"), "grid");
        drop(phone);

        let desktop = Frame::new(1100, ambre_canvas::Theme::Light, three()).await;
        assert_eq!(desktop.style(".ambre-home-tabbar", "display"), "none");
        assert_eq!(desktop.style(".ambre-home-fab", "display"), "none");
        assert_eq!(desktop.style(".ambre-home-side", "display"), "flex");
        let name = desktop.rect(".ambre-home-row .ambre-home-name");
        let rest = desktop.rect(".ambre-home-row .ambre-home-edited");
        assert!(rest.top() < name.bottom(), "a desktop row takes one line");
        assert_eq!(desktop.rect(".ambre-home-row").height(), 44.0);
    }

    /// `CHROME-536`, `CHROME-537`. In both themes, the text of a row and of a
    /// band heading holds 4.5:1 on the list and on a lit row. A kind tile
    /// takes no accent.
    #[wasm_bindgen_test]
    async fn the_rows_read_at_four_and_a_half_to_one_and_no_tile_takes_the_accent() {
        let owner = Owner::new();
        owner.set();
        for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
            let frame = Frame::new(1100, theme, every_text()).await;
            let grounds = [
                rgb(&frame.style(".ambre-home", "background-color")),
                rgb(&frame.style(".ambre-home-side", "background-color")),
            ];
            for text in [
                ".ambre-home-name",
                ".ambre-home-untitled",
                ".ambre-home-band",
                ".ambre-home-edited",
                ".ambre-home-sharing",
                ".ambre-home-owner",
                ".ambre-home-alone",
            ] {
                let ink = rgb(&frame.style(text, "color"));
                for ground in grounds {
                    let ratio = ink.contrast(ground);
                    assert!(ratio >= 4.5, "{theme:?} {text}: {ratio:.2}");
                }
            }
            let accent = rgb(&frame.style(".ambre-home-fab", "background-color"));
            let tiles = frame.inner.query_selector_all(".ambre-home-tile").unwrap();
            assert!(tiles.length() > 0);
            for i in 0..tiles.length() {
                let tile: web_sys::Element = tiles.item(i).unwrap().dyn_into().unwrap();
                let style = frame
                    .inner
                    .default_view()
                    .unwrap()
                    .get_computed_style(&tile)
                    .unwrap()
                    .unwrap();
                for property in ["color", "background-color", "border-top-color"] {
                    let value = rgb(&style.get_property_value(property).unwrap());
                    assert_ne!(
                        value, accent,
                        "{theme:?} a tile takes the accent as {property}"
                    );
                }
            }
        }
    }
}
