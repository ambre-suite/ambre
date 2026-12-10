//! The rail of the home: the Ambre menu, the navigation between the lists
//! and the spaces of the user.

use super::*;

/// The Ambre menu of the home: Ambre home, New document, Open a file...,
/// Keyboard shortcuts and Help, in that order (`CHROME-508`).
pub(super) fn ambre_menu(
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
pub(super) fn navigation(
    rows: Rows,
    murmure: MurmureRelay,
    docs: RwSignal<Vec<DocItem>>,
) -> impl IntoView {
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
        </nav>
    }
}

/// The path of the Murmure page on its first space, or on none.
pub(super) fn murmure_path(murmure: MurmureRelay) -> String {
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
pub(super) fn spaces(murmure: MurmureRelay) -> impl IntoView {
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
