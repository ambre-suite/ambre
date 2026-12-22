//! The header of a document page. It names the document and lets its name be
//! edited, shows who else is on it, and lays out the rows of the shell.

use super::*;

/// The header every application shares (`ambre-spec-shell.md` section 2).
/// It holds the Ambre menu, the name of the document and its sync state.
/// The field that opens the palette follows, then Share and the avatar menu.
/// The theme sits in the avatar menu and the about dialog in the Ambre menu.
/// The side of the panel sits in the header of the panel.
#[component]
pub(super) fn ShellHeader(
    theme_ctl: ambre_canvas::ThemeControl,
    to_logic: crate::outbox::ShellOutbox,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    toasts: Toasts,
    chrome_status: RwSignal<ChromeStatus>,
    current_doc: RwSignal<Option<Id<Document>>>,
    share_open: RwSignal<ambre_chrome::Openness>,
    about_open: RwSignal<ambre_chrome::Openness>,
    /// The settings dialog, which the Settings entry of the avatar menu
    /// opens (`CHROME-313`).
    settings_open: RwSignal<ambre_chrome::Openness>,
    username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    me: RwSignal<Option<Id<User>>>,
    /// The collaborators of a document, and the members who name them
    /// (`CHROME-264`).
    peers: RwSignal<Option<crate::shell::DocPeers>>,
    members: RwSignal<Vec<MemberInfo>>,
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    /// The palette command of the booted application.
    palette: Option<&'static ambre_chrome::commands::Command>,
    /// The table of the booted application, whose commands the two menus
    /// show by their home region.
    table: &'static [ambre_chrome::commands::Command],
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    /// The rows of the Ambre menu the page holds unavailable.
    #[prop(optional, into)]
    disabled: Option<Signal<Vec<StaticKey<Commands>>>>,
    /// The application the page booted, which names itself after the mark on a page that
    /// binds no document (the Murmure layout spec).
    #[prop(optional)]
    booted: Option<DocType>,
    /// Whether the document holds a selection, and the fold of its context
    /// panel. The header offers the properties of the document while nothing
    /// is selected and the panel is folded (`CHROME-268`). A page with no
    /// panel passes neither.
    #[prop(optional_no_strip)]
    properties: Option<(
        Signal<ambre_chrome::Selection>,
        RwSignal<ambre_chrome::Fold>,
    )>,
) -> impl IntoView {
    // A Murmure page names its application after the mark (the Murmure layout spec). Its
    // search field goes to a channel as well as to a command.
    let (app_name, search_label) = match booted {
        Some(DocType::Murmure) => (
            Some("Murmure"),
            Some(ambre_chrome::commands::tr!(
                "Search or go to\u{2026}",
                "Rechercher ou aller \u{e0}\u{2026}"
            )),
        ),
        _ => (None, None),
    };
    // The menu redraws its items, so the toggle is `Copy`: the control of the
    // canvas theme stays on this thread, in a local store.
    let theme_ctl = StoredValue::new_local(theme_ctl);
    let to_logic = StoredValue::new_local(to_logic);
    let toggle_theme = move |_| {
        theme_ctl.with_value(|ctl| {
            to_logic.with_value(|outbox| toggle_theme(ctl, theme_sig, outbox, toasts));
        });
    };
    // The entry ends the session as the control of the home screen does
    // (`CHROME-312`).
    let sign_out = move |_| to_logic.with_value(sign_out);
    // A rename from the name field takes the path of the document list
    // (`CHROME-263`). The list follows at once, and again on the relay's
    // `DocumentRenamed`; a refused send keeps the old name (`BUS-018`).
    let rename = Callback::new(
        move |(document_id, name): (Id<Document>, ambre_core::Validated<ambre_core::Name>)| {
            let sent = to_logic.with_value(|outbox| {
                outbox.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::RenameDocument {
                        document_id,
                        name: name.clone(),
                    },
                })
            });
            if sent.accepted() {
                docs.update(|list| {
                    if let Some(item) = list.iter_mut().find(|d| d.document_id == document_id) {
                        item.name = Some(name);
                    }
                });
            }
        },
    );
    view! {
        <HeaderTitle docs=docs current_doc=current_doc palette=palette table=table on_command=on_command about_open=about_open disabled=disabled app_name=app_name on_rename=Some(rename) toasts=Some(toasts) file_menu=booted.and_then(file_menu) booted=booted.unwrap_or(DocType::Prose) />
        // Murmure shows the sync state only when it is in trouble (`CHROME-397`).
        <SyncBadge
            status=chrome_status.into()
            shown=if booted == Some(DocType::Murmure) { SyncShown::OnTrouble } else { SyncShown::Always }
        />
        {expiry_chip(docs, current_doc)}
        {properties.map(|(selection, fold)| view! { <DocProperties selection=selection fold=fold current_doc=current_doc /> })}
        {palette.map(|command| view! { <ambre_chrome::CommandSearch command=command on_command=on_command label=search_label /> })}
        <div class="ambre-header-end">
            <HeaderPeers peers=peers members=members me=me current_doc=current_doc />
            <Show when=move || current_doc.get().is_some()>
                <ambre_chrome::PrimaryButton
                    icon=icondata::LuShare
                    label=ambre_chrome::commands::tr!("Share", "Partager")
                    expanded=share_open
                    on_press=Callback::new(move |()| share_open.set(ambre_chrome::Openness::Open))
                />
            </Show>
            // The account and the settings of the person (`CHROME-156`).
            <AccountMenu account=AccountWiring {
                username,
                me,
                members,
                theme: theme_sig,
                on_theme: Callback::new(move |()| toggle_theme(())),
                settings_open,
                on_sign_out: Callback::new(move |()| sign_out(())),
            } />
        </div>
    }
}

/// What the avatar menu reads and runs: the user, the theme, the settings
/// dialog and the sign-out.
#[derive(Clone, Copy)]
pub(crate) struct AccountWiring {
    pub(crate) username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    pub(crate) me: RwSignal<Option<Id<User>>>,
    /// The member list that names the address of the user (`CHROME-310`).
    pub(crate) members: RwSignal<Vec<MemberInfo>>,
    pub(crate) theme: RwSignal<ambre_canvas::Theme>,
    pub(crate) on_theme: Callback<()>,
    pub(crate) settings_open: RwSignal<ambre_chrome::Openness>,
    pub(crate) on_sign_out: Callback<()>,
}

/// The avatar menu of the header: the account and the settings of the person
/// (`CHROME-156`). The home adds the passphrase change before the sign-out
/// (`CHROME-507`).
#[component]
pub(crate) fn AccountMenu(
    account: AccountWiring,
    /// Opens the passphrase form of the account, on the home alone.
    #[prop(optional_no_strip)]
    passphrase: Option<Callback<()>>,
) -> impl IntoView {
    let AccountWiring {
        username,
        me,
        members,
        theme: theme_sig,
        on_theme,
        settings_open,
        on_sign_out,
    } = account;
    let toggle_theme = move |_| on_theme.run(());
    let sign_out = move |_| on_sign_out.run(());
    let limits = use_context::<crate::shell::LimitsContext>();
    // The picture of the user: pick one, or remove the one set (`PROFILE-004`,
    // `PROFILE-007`).
    // A stored handle, so each closure below stays `Copy`.
    let outbox =
        use_context::<crate::Wiring>().map(|w| StoredValue::new_local((w.to_logic, w.toasts)));
    let book = use_context::<ambre_chrome::AvatarBook>();
    let pick = move |_| {
        if let Some((to_logic, toasts)) = outbox.map(|o| o.get_value()) {
            crate::avatars::pick_picture(to_logic, toasts);
        }
    };
    let remove = move |_| {
        if let Some((to_logic, _)) = outbox.map(|o| o.get_value()) {
            to_logic.send(ambre_logic::app::LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: ambre_bus::RestCommand::RemoveAvatar,
            });
        }
    };
    let has_picture = move || {
        book.zip(me.get())
            .is_some_and(|(book, user)| book.source_of(user).is_some())
    };
    view! {
            <ambre_chrome::HeaderMenu
                label=ambre_chrome::commands::tr!("Account", "Compte")
                class={StaticKey::<ambre_core::CssClasses>::new("ambre-account-menu")}
                trigger={move || {
                    // The user's initials on their identity colour, the
                    // accent until the session names them (`PROFILE-002`).
                    view! {
                        <span
                            class="ambre-avatar"
                            title=move || username.get().map(ambre_core::Validated::into_string).unwrap_or_else(|| ambre_chrome::commands::tr!("Signed out", "D\u{e9}connect\u{e9}").to_owned())
                            style:background=move || me.get().map(|user| ambre_draw::peer_rgb(&user).to_string())
                            style:color=move || me.get().map(|user| ambre_draw::peer_rgb(&user).initials_ink().to_string())
                        >
                            {ambre_chrome::avatar_face(me.into(), move || ambre_chrome::avatar_initials(username.get().as_ref().map_or("", ambre_core::Validated::as_str)))}
                        </span>
                    }
                }}
            >
                // The name and the address, then Settings, the theme with its
                // value, and Sign out (`CHROME-309`). The address is the one
                // the member list of the open document holds for this user
                // (`CHROME-310`).
                <div class="ambre-menu-who">
                    <b>{move || username.get().map(ambre_core::Validated::into_string).unwrap_or_else(|| ambre_chrome::commands::tr!("Signed out", "D\u{e9}connect\u{e9}").to_owned())}</b>
                    {move || members.with(|list| own_address(list, me.get())).map(|address| view! { <small class="ambre-menu-address">{address.as_str().to_owned()}</small> })}
                </div>
                <hr class="ambre-menu-sep" />
                {move || space_line(limits.map(|l| l.limits.get()).unwrap_or_default())}
                <button role="menuitem" class="ambre-menu-item ambre-menu-picture" on:click=pick>
                    <Icon icon=icondata::LuImage />
                    <span>{ambre_chrome::commands::tr!("Choose a picture...", "Choisir une photo...")}</span>
                </button>
                {move || has_picture().then(|| view! {
                    <button role="menuitem" class="ambre-menu-item ambre-menu-remove-picture" on:click=remove>
                        <Icon icon=icondata::LuImageOff />
                        <span>{ambre_chrome::commands::tr!("Remove the picture", "Retirer la photo")}</span>
                    </button>
                })}
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-settings"
                    aria-haspopup="dialog"
                    aria-keyshortcuts=super::super::header::SETTINGS_CHORD.to_string()
                    on:click=move |_| settings_open.set(ambre_chrome::Openness::Open)
                >
                    <Icon icon=icondata::LuSlidersVertical />
                    <span>{ambre_chrome::commands::tr!("Settings", "Param\u{e8}tres")}</span>
                    <ambre_chrome::Kbd binding=super::super::header::SETTINGS_CHORD />
                </button>
                <button role="menuitem" class="ambre-menu-item ambre-menu-theme" on:click=toggle_theme>
                    <Icon icon=icondata::LuMoon />
                    <span>{ambre_chrome::commands::tr!("Theme", "Th\u{e8}me")}</span>
                    <span class="ambre-menu-value">
                        {move || if theme_sig.get() == ambre_canvas::Theme::Dark {
                            ambre_chrome::commands::tr!("dark", "sombre")
                        } else {
                            ambre_chrome::commands::tr!("light", "clair")
                        }}
                    </span>
                </button>
                {passphrase.map(|open| view! {
                    <button role="menuitem" class="ambre-menu-item ambre-change-passphrase" aria-haspopup="dialog" on:click=move |_| open.run(())>
                        <Icon icon=icondata::LuKeyRound />
                        <span>{ambre_chrome::commands::tr!("Change passphrase...", "Changer la phrase de passe...")}</span>
                    </button>
                })}
                <hr class="ambre-menu-sep" />
                <button role="menuitem" class="ambre-menu-item ambre-menu-sign-out" on:click=sign_out>
                    <Icon icon=icondata::LuLogOut />
                    <span>{ambre_chrome::commands::tr!("Sign out", "Se d\u{e9}connecter")}</span>
                </button>
            </ambre_chrome::HeaderMenu>
    }
}

/// The date the relay deletes the open document, right after the sync state
/// (`CHROME-479`). Inside the warning window it counts the days left in the
/// accent colour (`CHROME-480`). A phone shows it inside the window alone,
/// as the days left (`CHROME-481`). No retention, no chip (`CHROME-485`).
pub(super) fn expiry_chip(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let limits = use_context::<crate::shell::LimitsContext>();
    move || {
        let (at, retention) = listed_expiry(limits, docs, current_doc)?;
        Some(crate::limits::chip_view(
            at,
            retention,
            crate::limits::ChipPlace::Header,
        ))
    }
}

/// When the relay deletes the open document, as this device listed it, and
/// the retention of the instance. `None` with no retention.
fn listed_expiry(
    limits: Option<crate::shell::LimitsContext>,
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> Option<(
    ambre_core::Instant<ambre_core::Relayed>,
    ambre_core::TimeSpan<ambre_core::Sec>,
)> {
    let retention = limits?.limits.with(|l| l.retention)?;
    let id = current_doc.get()?;
    let at = docs.with(|list| {
        list.iter()
            .find(|d| d.document_id == id)
            .and_then(|d| d.expires_at)
    })?;
    Some((at, retention))
}

/// The line that heads the document sheet of a phone: the date the relay
/// deletes the open document and the rule (`CHROME-481`).
pub(super) fn sheet_lead() -> Signal<Option<String>> {
    let limits = use_context::<crate::shell::LimitsContext>();
    let Some(wiring) = use_context::<crate::Wiring>() else {
        return Signal::default();
    };
    let (docs, current_doc) = (wiring.docs, wiring.current_doc);
    Signal::derive(move || {
        let (at, retention) = listed_expiry(limits, docs, current_doc)?;
        let now = ambre_core::Instant::<ambre_core::UnixMs>::new(js_sys::Date::now() as u64);
        Some(crate::limits::expiry(at, now).sheet_lead(retention))
    })
}

/// The card of a document the relay no longer holds, in place of the
/// loading screen (`CHROME-486`, `CHROME-487`). A document this device listed
/// names its expiry and its date. A link it never listed names the retention
/// among the causes.
pub(super) fn gone_card(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let limits = use_context::<crate::shell::LimitsContext>();
    move || {
        let context = limits?;
        let id = current_doc
            .get()
            .filter(|id| context.gone.get() == Some(*id))?;
        let retention = context.limits.with(|l| l.retention)?;
        let listed = docs.with(|list| {
            list.iter()
                .find(|d| d.document_id == id)
                .map(|d| (d.name.clone(), d.expires_at))
        });
        let (head, body) = match listed {
            Some((name, at)) => (
                ambre_chrome::commands::tr!(
                    "This document was deleted",
                    "Ce document a \u{e9}t\u{e9} supprim\u{e9}"
                ),
                view! {
                    {crate::limits::rule_sentence(retention)}
                    " "
                    <b>{ambre_chrome::ComposedName::or_placeholder(name.as_ref()).into_view()}</b>
                    {[
                        ambre_chrome::commands::tr!(" expired on ", " a expir\u{e9} le "),
                        &at.map(|at| crate::limits::Date::of(at).long()).unwrap_or_default(),
                        ".",
                    ]
                    .concat()}
                }
                .into_any(),
            ),
            None => (
                ambre_chrome::commands::tr!(
                    "This document cannot be opened",
                    "Ce document ne peut pas s'ouvrir"
                ),
                [
                    ambre_chrome::commands::tr!(
                        "It does not exist, you have no access to it, or it expired: ",
                        "Il n'existe pas, vous n'y avez pas acc\u{e8}s, ou il a expir\u{e9}\u{a0}: "
                    ),
                    &crate::limits::rule_clause(retention),
                ]
                .concat()
                .into_any(),
            ),
        };
        Some(view! {
            <div class="ambre-doc-gone">
                <div class="ambre-gone-card" role="alert">
                    <h3>{head}</h3>
                    <p>{body}</p>
                    <a class="ambre-gone-home" href="/" rel="external">
                        <Icon icon=icondata::LuHouse />
                        {ambre_chrome::commands::tr!("Ambre home", "Accueil Ambre")}
                    </a>
                </div>
            </div>
        })
    }
}

/// The space of the user in the avatar menu, between the address and
/// Settings, as a line that runs nothing (`CHROME-484`). It gives the space
/// used and the cap, then the space left or the way out. No cap, no line
/// (`CHROME-586`).
fn space_line(limits: ambre_bus::InstanceLimits) -> Option<AnyView> {
    let space = limits.cap?;
    let class = if space.is_full() {
        "ambre-menu-space ambre-menu-space-full"
    } else {
        "ambre-menu-space"
    };
    Some(
        view! {
            <div class=class>{crate::limits::space_view(space, crate::limits::SpaceTail::Left)}</div>
            <hr class="ambre-menu-sep" />
        }
        .into_any(),
    )
}

/// The address of the user `me` in the member list of the open document
/// (`CHROME-310`). `None` until the list names the user.
fn own_address(members: &[MemberInfo], me: Option<Id<User>>) -> Option<ambre_core::Email> {
    let me = me?;
    members
        .iter()
        .find(|m| m.user_id == me)
        .map(|m| m.email.clone())
}

/// The optional rows of the shell each application lays out (`CHROME-199`).
/// The formula bar is Trame's alone, and Trame's sheet tabs sit in the status
/// bar, not in the tab strip (`CHROME-162`). No document page
/// lays out a command bar. A Prose page and a Trame sheet format from the
/// context panel (`CHROME-159`). A board docks no bar of menus, since each
/// command of the board lives in its home region (`CHROME-160`). Murmure
/// builds its own shell.
pub(crate) fn shell_rows(kind: DocType) -> ambre_chrome::ShellRows {
    use ambre_chrome::RowShown::{Absent, Shown};
    match kind {
        DocType::Trame => ambre_chrome::ShellRows {
            toolbar: Absent,
            formula_bar: Shown,
            tabs: Absent,
        },
        DocType::Toile => ambre_chrome::ShellRows {
            toolbar: Absent,
            formula_bar: Absent,
            tabs: Absent,
        },
        DocType::Prose => ambre_chrome::ShellRows {
            toolbar: Absent,
            formula_bar: Absent,
            tabs: Absent,
        },
        DocType::Murmure => ambre_chrome::ShellRows {
            toolbar: Shown,
            formula_bar: Absent,
            tabs: Absent,
        },
        // No route boots the settings document, so it lays out no row.
        DocType::Settings => ambre_chrome::ShellRows {
            toolbar: Absent,
            formula_bar: Absent,
            tabs: Absent,
        },
    }
}

/// The Ambre menu on the mark, then the name of the open document, at the
/// start of the header (`CHROME-203`). The menu opens on the way home
/// (`CHROME-155`, `CHROME-204`), then offers the command palette
/// (`CHROME-169`) and the about dialog. The name is the one the document
/// list holds, composed at the point of use (`CHROME-080`).
///
/// A plain click on the way home goes home in place. It takes the
/// navigation the launcher opens a document with, so the address bar and
/// the frame loop follow. The router's own anchor handling moves its state
/// and leaves the address unchanged, as no `Routes` completes the
/// navigation. A modified click keeps the browser's own behaviour, a new tab
/// for example.
#[component]
pub(crate) fn HeaderTitle(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
    /// The palette command of the booted application.
    palette: Option<&'static ambre_chrome::commands::Command>,
    /// The table of the booted application. Each command it homes in the
    /// Ambre menu is a row, after the palette (`CHROME-154`).
    table: &'static [ambre_chrome::commands::Command],
    /// The one command path of the shell.
    on_command: Callback<StaticKey<Commands>>,
    about_open: RwSignal<ambre_chrome::Openness>,
    /// The rows the page holds unavailable.
    #[prop(optional_no_strip)]
    disabled: Option<Signal<Vec<StaticKey<Commands>>>>,
    /// The name of the application after the mark, on a page that binds no document
    /// (the Murmure layout spec).
    #[prop(optional_no_strip)]
    app_name: Option<&'static str>,
    /// Renames the open document, from the name field (`CHROME-263`). A page
    /// that passes none shows the field read-only.
    #[prop(optional_no_strip)]
    on_rename: Option<Callback<(Id<Document>, ambre_core::Validated<ambre_core::Name>)>>,
    /// Where a refused name is told.
    #[prop(optional_no_strip)]
    toasts: Option<Toasts>,
    /// The file entries of the booted application. With them the menu takes
    /// the entries of the shared chrome mockup (`CHROME-296`).
    #[prop(optional_no_strip)]
    file_menu: Option<&'static ambre_chrome::commands::FileMenu>,
    /// The application the page booted, which a new document of another kind
    /// leaves (`CHROME-368`). Prose by default.
    #[prop(optional)]
    booted: Option<DocType>,
) -> impl IntoView {
    let skip = palette.map(|c| c.id);
    let booted = booted.unwrap_or(DocType::Prose);
    // The list of the keyboard shortcuts outlives the menu that opens it
    // (`CHROME-371`).
    let shortcuts_open = RwSignal::new(ambre_chrome::Openness::Closed);
    // The chords of Print, Rename and Keyboard shortcuts answer while the
    // menu is closed (`CHROME-372`).
    if let Some(menu) = file_menu {
        super::super::header::listen_to_file_chords(menu, on_command, shortcuts_open);
    }
    let disabled = disabled.unwrap_or_else(|| Signal::stored(Vec::new()));
    let navigate = leptos_router::hooks::use_navigate();
    let go_home = Callback::new(move |ev: web_sys::MouseEvent| {
        let modified =
            ev.button() != 0 || ev.ctrl_key() || ev.meta_key() || ev.shift_key() || ev.alt_key();
        if !modified {
            ev.prevent_default();
            navigate("/", Default::default());
        }
    });
    view! {
        <ambre_chrome::HeaderMenu
            label=ambre_chrome::commands::tr!("Ambre menu", "Menu Ambre")
            class={StaticKey::<ambre_core::CssClasses>::new("ambre-brand")}
            request=if file_menu.is_some() { ambre_chrome::MenuRequest::Export } else { ambre_chrome::MenuRequest::None }
            trigger={move || view! {
                <span class="ambre-mark" aria-hidden="true"></span>
                <span class="ambre-brand-name">"Ambre"</span>
                {app_name.map(|app| view! { <span class="ambre-brand-app">{format!("\u{b7} {app}")}</span> })}
                // The Murmure mockup draws no chevron after the name of its application
                // (the Murmure layout spec, the look of the sidebar).
                {app_name.is_none().then(|| view! { <Icon icon=icondata::LuChevronDown /> })}
            }}
        >
            {match file_menu {
                Some(menu) => view! {
                    <super::super::header::FileRows
                        menu=menu
                        palette=palette
                        on_command=on_command
                        about_open=about_open
                        shortcuts_open=shortcuts_open
                        go_home=go_home
                        booted=booted
                    />
                }
                .into_any(),
                None => view! {
                        <a role="menuitem" class="ambre-menu-item ambre-menu-home" href="/" on:click=move |ev| go_home.run(ev)>
                            <Icon icon=icondata::LuLayoutGrid />
                            <span>{ambre_chrome::commands::tr!("All documents", "Tous les documents")}</span>
                        </a>
                        {palette.map(|command| {
                            let id = command.id;
                            view! {
                                <button
                                    role="menuitem"
                                    class="ambre-menu-item ambre-menu-palette"
                                    data-reach=ambre_chrome::commands::Reach::Command(id).marker()
                                    on:click=move |_| on_command.run(id)
                                >
                                    <Icon icon=icondata::LuSearch />
                                    <span>{ambre_chrome::commands::shown(&ambre_chrome::SEARCH_LABEL)}</span>
                                </button>
                            }
                        })}
                        <HomedRows
                            table=table
                            region=ambre_chrome::commands::Home::AmbreMenu
                            skip=skip
                            on_command=on_command
                            disabled=disabled
                        />
                        <button
                            role="menuitem"
                            class="ambre-menu-item ambre-menu-about"
                            aria-haspopup="dialog"
                            on:click=move |_| about_open.set(ambre_chrome::Openness::Open)
                        >
                            <Icon icon=icondata::LuCircleHelp />
                            <span>{ambre_chrome::commands::tr!("About Ambre", "\u{c0} propos d'Ambre")}</span>
                        </button>
                }
                .into_any(),
            }}
        </ambre_chrome::HeaderMenu>
        {file_menu.map(|_| view! { <super::super::header::ShortcutsDialog open=shortcuts_open table=table /> })}
        {move || current_doc.get().map(|document_id| view! { <DocNameField docs=docs document_id=document_id on_rename=on_rename toasts=toasts /> })}
    }
}

/// The collaborators with a session open on the document, left of Share
/// (`CHROME-264`): the initials of each on their colour, overlapping. The
/// title names them all. A collaborator the member list does not name yet
/// reads as a dash until the list lands.
#[component]
fn HeaderPeers(
    peers: RwSignal<Option<crate::shell::DocPeers>>,
    members: RwSignal<Vec<MemberInfo>>,
    me: RwSignal<Option<Id<User>>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    move || {
        let here = current_doc.get();
        let own = me.get();
        // Each collaborator with the name the member list holds, this user
        // left out. The stack is small, so a change redraws it whole.
        let shown: Vec<(Id<User>, String)> = peers.with(|held| match held {
            Some(crate::shell::DocPeers { document_id, users }) if Some(*document_id) == here => {
                members.with(|list| {
                    users
                        .iter()
                        .filter(|user| Some(**user) != own)
                        .map(|user| {
                            let name = list
                                .iter()
                                .find(|m| m.user_id == *user)
                                .map(|m| m.display_name.as_str().to_owned())
                                .unwrap_or_default();
                            (*user, name)
                        })
                        .collect()
                })
            }
            _ => Vec::new(),
        });
        // The order of their names, as the mockup reads them, whatever order
        // the sessions opened in (`CHROME-374`).
        let mut shown = shown;
        shown.sort_by_cached_key(|(_, name)| name.to_lowercase());
        (!shown.is_empty()).then(|| {
            let names: Vec<&str> = shown.iter().map(|(_, name)| name.as_str()).collect();
            let title = format!(
                "{} {}",
                ambre_chrome::commands::tr!("Also in the document:", "\u{c9}galement dans le document\u{a0}:"),
                names.join(", ")
            );
            let avatars = shown
                .iter()
                .map(|(user, name)| {
                    view! {
                        <span class="ambre-avatar" aria-hidden="true" style:background=ambre_draw::peer_rgb(user).to_string() style:color=ambre_draw::peer_rgb(user).initials_ink().to_string()>
                            {ambre_chrome::avatar_face(Signal::stored(Some(*user)), { let initials = ambre_chrome::avatar_initials(name); move || initials.clone() })}
                        </span>
                    }
                })
                .collect_view();
            view! { <div class="ambre-peers" title=title.clone() role="group" aria-label=title>{avatars}</div> }
        })
    }
}

/// The button that opens the properties of the document, while nothing is
/// selected (`CHROME-268`). It opens the context panel, which shows the
/// document when nothing is selected, and stays beside the open panel, as
/// the mockup draws it (`CHROME-378`). The stylesheet shows it on a phone
/// alone: a desktop reaches the panel from its rail (`CHROME-385`).
#[component]
fn DocProperties(
    selection: Signal<ambre_chrome::Selection>,
    fold: RwSignal<ambre_chrome::Fold>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let shown = move || {
        current_doc.with(Option::is_some) && selection.get() == ambre_chrome::Selection::Empty
    };
    move || {
        shown().then(|| {
            view! {
                <ambre_chrome::IconButton
                    icon=icondata::LuSlidersVertical
                    label=Signal::stored(ambre_chrome::commands::tr!("Document properties", "Propri\u{e9}t\u{e9}s du document").to_owned())
                    class="ambre-doc-props"
                    look=ambre_chrome::IconLook::Ghost
                    on_press=Callback::new(move |()| {
                        fold.set(ambre_chrome::Fold::Open);
                        // A page that holds its phone sheet back opens it
                        // on this request (`CHROME-459`).
                        ambre_chrome::show_panel();
                    })
                />
            }
        })
    }
}

/// The name of the open document, edited in place (`CHROME-263`). The field
/// holds the stored name alone. An unnamed document shows the placeholder as
/// the hint of an empty field, so the placeholder is never stored
/// (`CHROME-080`). Enter or a blur renames the document; Escape restores the
/// stored name. A name past its budget is refused and the field stays open
/// (`SYNC-178`).
#[component]
fn DocNameField(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    document_id: Id<Document>,
    on_rename: Option<Callback<(Id<Document>, ambre_core::Validated<ambre_core::Name>)>>,
    toasts: Option<Toasts>,
) -> impl IntoView {
    // The stored name, or the empty text of an unnamed document.
    let stored_text = move || {
        docs.with(|list| {
            list.iter()
                .find(|d| d.document_id == document_id)
                .and_then(|d| d.name.as_ref())
                .map_or_else(String::new, |n| n.as_str().trim().to_owned())
        })
    };
    let field = NodeRef::<leptos::html::Input>::new();
    let restore = move || {
        if let Some(input) = field.get_untracked() {
            input.set_value(&stored_text());
        }
    };
    let commit = move || {
        let Some(input) = field.get_untracked() else {
            return;
        };
        let typed = input.value();
        let Ok(name) = ambre_core::Validated::<ambre_core::Name>::parse(typed.trim()) else {
            if let Some(toasts) = toasts {
                toasts.warning(ambre_core::NAME_TOO_LONG);
            }
            return;
        };
        let unchanged = untrack(stored_text) == name.as_str();
        if ambre_core::name_is_empty(&name) || unchanged {
            restore();
            return;
        }
        if let Some(rename) = on_rename {
            rename.run((document_id, name));
        }
    };
    view! {
        <input
            class="ambre-doc-name"
            type="text"
            spellcheck="false"
            autocomplete="off"
            node_ref=field
            aria-label=ambre_chrome::commands::tr!("Document name", "Nom du document")
            readonly=on_rename.is_none()
            placeholder=ambre_chrome::ComposedName::untitled_hint()
            prop:value=stored_text
            on:keydown=move |ev| match ev.key().as_str() {
                "Enter" => {
                    ev.prevent_default();
                    commit();
                    if let Some(input) = field.get_untracked() {
                        let _ = input.blur();
                    }
                }
                "Escape" => {
                    restore();
                    if let Some(input) = field.get_untracked() {
                        let _ = input.blur();
                    }
                }
                _ => {}
            }
            on:blur=move |_| commit()
        />
    }
}
