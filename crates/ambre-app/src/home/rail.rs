//! The rail of the home: the Ambre menu, the navigation between the lists
//! and the spaces of the user.

use super::*;

/// The Ambre menu of the home, its entries in the order of `CHROME-508`.
/// Trash shows on a phone alone (`CHROME-656`). Ambre home
/// reads as the current page (`CHROME-611`), and Keyboard shortcuts shows
/// its chord (`CHROME-609`).
pub(super) fn ambre_menu(
    create: Callback<DocType>,
    open_file: Callback<()>,
    open_trash: Callback<()>,
    about_open: RwSignal<Openness>,
    shortcuts_open: RwSignal<Openness>,
) -> impl IntoView {
    let kinds = RwSignal::new(Openness::Closed);
    view! {
        <ambre_chrome::HeaderMenu
            label=ambre_chrome::commands::tr!("Ambre menu")
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-brand")}
            trigger=move || view! {
                <span class="ambre-mark" aria-hidden="true"></span>
                <span class="ambre-brand-name">"Ambre"</span>
                <Icon icon=icondata::LuChevronDown />
            }
        >
            <button r#type="button" role="menuitem" class="ambre-menu-item ambre-home-entry" aria-current="page">
                <Icon icon=icondata::LuHouse />
                <span>{ambre_chrome::commands::tr!("Ambre home")}</span>
            </button>
            <div class="ambre-menu-sub">
                <button
                    r#type="button"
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
                    <span>{ambre_chrome::commands::tr!("New document")}</span>
                    <Icon icon=icondata::LuChevronRight />
                </button>
                <Show when=move || kinds.get() == Openness::Open>
                    <div class="ambre-submenu ambre-new-menu" role="group">
                        {DocType::creatable()
                            .iter()
                            .map(|&kind| view! {
                                <button
                                    r#type="button"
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
            <button r#type="button" role="menuitem" class="ambre-menu-item ambre-menu-import" on:click=move |_| open_file.run(())>
                <Icon icon=icondata::LuFileUp />
                <span>{open_file_label()}</span>
            </button>
            // The navigation holds the trash; a phone has no navigation.
            <button r#type="button" role="menuitem" class="ambre-menu-item ambre-menu-trash" on:click=move |_| open_trash.run(())>
                <Icon icon=icondata::LuTrash2 />
                <span>{Place::Trash.title()}</span>
            </button>
            <hr class="ambre-menu-sep" />
            <button
                r#type="button"
                role="menuitem"
                class="ambre-menu-item ambre-menu-shortcuts"
                aria-haspopup="dialog"
                on:click=move |_| shortcuts_open.set(Openness::Open)
            >
                <Icon icon=icondata::LuKeyboard />
                <span>{ambre_chrome::commands::tr!("Keyboard shortcuts")}</span>
                <ambre_chrome::Kbd binding=crate::shell::SHORTCUTS_CHORD />
            </button>
            <button
                r#type="button"
                role="menuitem"
                class="ambre-menu-item ambre-menu-help"
                aria-haspopup="dialog"
                on:click=move |_| about_open.set(Openness::Open)
            >
                <Icon icon=icondata::LuCircleHelp />
                <span>{ambre_chrome::commands::tr!("Help")}</span>
            </button>
        </ambre_chrome::HeaderMenu>
    }
}

/// The path of the Murmure page that shows `space`.
fn space_path(space: Id<Space>) -> String {
    crate::route::doc_path(DocType::Murmure, space.document_id())
}

/// The navigation: the two views of the list, the trash, then the spaces of
/// Murmure (`CHROME-511`, `CHROME-656`, `CHROME-524`). Its foot stays free for the limits of the
/// instance. A query reads every document, so it marks no view
/// (`CHROME-614`).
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
                r#type="button"
                class="ambre-home-nav"
                aria-current=move || {
                    (place.get() == target && rows.query.with(String::is_empty)).then_some("page")
                }
                on:click=move |_| if target == Place::Trash {
                    rows.open_trash();
                } else {
                    place.set(target);
                }
            >
                <Icon icon=icon />
                <span>{target.title()}</span>
                {(target != Place::Trash).then(|| view! {
                    <span class="ambre-home-count">{move || count(target.view())}</span>
                })}
            </button>
        }
    };
    view! {
        <nav class="ambre-home-side" aria-label=ambre_chrome::commands::tr!("Places")>
            {entry(Place::Documents, icondata::LuFileText)}
            {entry(Place::Shared, icondata::LuUsers)}
            {entry(Place::Trash, icondata::LuTrash2)}
            <h2 class="ambre-home-side-head">
                "Murmure"
                <a rel="external" href=move || murmure_path(murmure)>{ambre_chrome::commands::tr!("Open")}</a>
            </h2>
            {spaces(murmure)}
            <span class="ambre-home-grow"></span>
            {move || limit_lines(rows.limits.get(), FootPlace::Navigation)}
        </nav>
    }
}

/// Where the lines of the limits sit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FootPlace {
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
pub(super) fn limit_lines(limits: ambre_bus::InstanceLimits, place: FootPlace) -> Option<AnyView> {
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
                <div class="ambre-home-meter" role="meter" aria-valuemin="0" aria-valuemax=max aria-valuenow=now aria-label=ambre_chrome::commands::tr!("Storage used")>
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
        view! { <div class=class aria-label=ambre_chrome::commands::tr!("Limits of this instance")>{lines}</div> }
            .into_any(),
    )
}

/// The notices of the limits above the list. One names each document inside
/// the warning window with its days left (`CHROME-533`). Another says, once
/// the cap of the user is reached, that a change stays on this device
/// (`CHROME-585`).
pub(super) fn limit_notices(rows: Rows) -> impl IntoView {
    move || {
        let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
        // No retention, no warning: the relay deletes nothing (`CHROME-586`).
        let retained = rows.limits.with(|l| l.retention.is_some());
        let mut soon: Vec<_> = rows.docs.with(|list| {
            if !retained {
                return Vec::new();
            }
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
                    ". Export a document from its Ambre menu to keep a copy."
                )
                .into_any(),
            );
            notices.push(crate::limits::notice(crate::limits::NoticeKind::Soon, body));
        }
        if let Some(space) = rows.limits.with(|l| l.cap.filter(|c| c.is_full())) {
            let body = vec![
                [
                    ambre_chrome::commands::tr!(" your account uses "),
                    &crate::limits::used_line(ambre_bus::StorageUse { stored: space.cap, ..space }),
                    ambre_chrome::commands::tr!(
                        ". A change stays on this device until you free space"
                    ),
                ]
                .concat()
                .into_any(),
                view! { <span class="ambre-home-wide">{ambre_chrome::commands::tr!(": delete a document you own, then empty the trash")}</span> }.into_any(),
                ".".into_any(),
            ];
            notices.push(crate::limits::notice(crate::limits::NoticeKind::Full, body));
        }
        notices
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
                <p class="ambre-home-side-empty">{ambre_chrome::commands::tr!("No space yet.")}</p>
                <a class="ambre-home-nav ambre-home-nav-quiet" rel="external" href=murmure_path(murmure)>
                    <Icon icon=icondata::LuPlus />
                    <span>{ambre_chrome::commands::tr!("Create or join a space")}</span>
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
                    ambre_chrome::commands::trf!("{}, new messages", name)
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
                <span>{ambre_chrome::commands::tr!("Create or join a space")}</span>
            </a>
        }
        .into_any()
    }
}
