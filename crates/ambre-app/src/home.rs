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

/// The rail of the home: the Ambre menu, the navigation and the spaces.
mod rail;
use rail::{FootPlace, limit_lines, limit_notices};
use rail::{ambre_menu, murmure_path, navigation, spaces};

/// What the home shows of a listing that failed or dropped an entry.
pub(crate) mod failure;

/// A row of the list: its details, its menu, its rename and its delete.
mod row;
pub(crate) use row::DeleteConfirm;
#[cfg(test)]
use row::LONG_PRESS;
use row::LeaveConfirm;
use row::list;

/// Whether the first listing of the session arrived (`CHROME-520`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Listing {
    /// No listing yet: the list shows placeholder rows.
    #[default]
    Waiting,
    /// The relay answered once.
    Arrived,
    /// The first listing failed: the failure and Retry show (`CHROME-587`).
    Failed(ambre_core::ApiFailure),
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
    /// The limits of the instance the last listing carried (`SRV-377`).
    pub(crate) limits: RwSignal<ambre_bus::InstanceLimits>,
    /// The document whose open failed under a retention, which the card of
    /// an expired document names (`CHROME-486`, `CHROME-487`).
    pub(crate) gone: RwSignal<Option<Id<Document>>>,
    /// The words that name each dropped entry (`CHROME-588`).
    pub(crate) unreadable: RwSignal<Option<String>>,
}

impl HomeState {
    pub(crate) fn new() -> Self {
        Self {
            listed: RwSignal::new(Listing::Waiting),
            owners: RwSignal::new(Owners::default()),
            relay: RwSignal::new(None),
            copies: RwSignal::new(HashSet::new()),
            limits: RwSignal::new(ambre_bus::InstanceLimits::default()),
            gone: RwSignal::new(None),
            unreadable: RwSignal::new(None),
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
                    {move || wiring.state.unreadable.with(failure::unreadable_notice)}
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
            Column::Spaces
        } else if let Listing::Failed(failure) = listed.get() {
            Column::Failed(failure)
        } else if listed.get() == Listing::Waiting {
            Column::Waiting
        } else if query.with(String::is_empty)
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
            Column::Failed(failure) => failure::list_failed(failure, listed, rows.to_logic),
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
#[path = "home_tests.rs"]
mod tests;
