// ambre-app/src/shell/app_root.rs
// The single root view (AppRoot): persistent chrome + canvas, landing overlay
// on `/`. Reads its wiring from context; the document binding is driven outside
// this tree by the per-frame route poll in `main`.

use super::super::*;
use super::call_bar::{CallBar, CallFloat, FollowBanner, RingAlert};
use super::header::HomedRows;
use super::prose_status::ProseFigures;
use super::share::{InviteLink, MurmureInviteLink, ShareInviteLink, ShareMembers};
use super::sync_badge::{SyncBadge, SyncShown};
use ambre_bus::DocType;
use ambre_bus::{Authored, Instant};
use ambre_chrome::Show;
use ambre_chrome::commands::{ClipboardWrite, PasteForm};
use ambre_core::{Commands, StaticKey};
use ambre_murmure::MurmurePane;
use ambre_murmure::chrome::{
    ChannelHeader, ChannelList, ChannelMentionConfirm, DeleteConfirm, EmojiPicker, InviteControl,
    KeyList, MarkBarPanel, MemberList, MentionPanel, MessageSearch, MurmureRelay, PhoneTabs,
    SpaceList, SpaceReady, SpaceScreen, ThreadHeader, UnprovenThreadsConfirm,
};

/// The table the command palette searches: the booted application's whole
/// declaration, never a menu's subset (`CHROME-008`). No application
/// borrows another's table.
pub(crate) fn palette_table(kind: DocType) -> &'static [ambre_chrome::commands::Command] {
    match kind {
        DocType::Toile => ambre_toile::ui::commands::COMMANDS,
        DocType::Prose => ambre_prose::commands::COMMANDS,
        DocType::Trame => trame_chrome::COMMANDS,
        DocType::Murmure => ambre_murmure::ui::commands::COMMANDS,
        // No page shows the settings document, so no table serves it.
        DocType::Settings => &[],
    }
}

/// The glyph resolver of the table `palette_table` gives (`CHROME-281`).
/// Murmure lists channels and resolves no command glyph.
pub(crate) fn palette_icon(
    kind: DocType,
) -> fn(&ambre_chrome::commands::Command) -> Option<icondata::Icon> {
    match kind {
        DocType::Toile => toile_chrome::icon_of,
        DocType::Prose => ambre_prose::chrome::icon_of,
        DocType::Trame => trame_chrome::icon_of,
        DocType::Murmure | DocType::Settings => |_| None,
    }
}

/// The rows of the shell the palette of `kind` lists after its table
/// (`CHROME-008`). A Murmure page keeps the palette of its own mockup.
pub(crate) fn palette_shell(kind: DocType) -> &'static [ambre_chrome::ShellRow] {
    match kind {
        DocType::Toile | DocType::Prose | DocType::Trame => &ambre_chrome::ShellRow::ALL,
        DocType::Murmure | DocType::Settings => &[],
    }
}

/// Switch the theme of the page and of the account, and say which one holds
/// (`CHROME-311`, `CHROME-467`). The theme follows the account (`SETTINGS-023`).
fn toggle_theme(
    theme_ctl: &ambre_canvas::ThemeControl,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    outbox: &crate::outbox::ShellOutbox,
    toasts: Toasts,
) {
    let next = switch_theme(theme_ctl);
    theme_sig.set(next);
    outbox.send(LogicCommand::ChangeSetting {
        change: ambre_client_core::SettingChange::Theme(crate::settings_view::chosen(next)),
    });
    let label = if next == ambre_canvas::Theme::Dark {
        ambre_chrome::commands::tr!("Dark theme", "Th\u{e8}me sombre")
    } else {
        ambre_chrome::commands::tr!("Light theme", "Th\u{e8}me clair")
    };
    toasts.info(label);
}

/// Ask the threads to end the session (`CHROME-312`, `CHROME-469`). The page
/// boots home afresh once the Sync worker confirms, and a refused request
/// leaves the control to press again (`BUS-018`).
fn sign_out(outbox: &crate::outbox::ShellOutbox) {
    let _ = outbox.send(LogicCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: RestCommand::Logout,
    });
}

/// What the rows of the shell in the palette act on.
struct ShellReach {
    theme_ctl: ambre_canvas::ThemeControl,
    theme_sig: RwSignal<ambre_canvas::Theme>,
    to_logic: crate::outbox::ShellOutbox,
    toasts: Toasts,
    settings_open: RwSignal<ambre_chrome::Openness>,
    /// Opens the home, as All documents of the Ambre menu does.
    home: Callback<()>,
}

/// The sink of the rows of the shell in the palette: each row acts as the
/// control it repeats (`CHROME-465` to `CHROME-469`).
fn shell_row_sink(reach: ShellReach) -> Callback<ambre_chrome::ShellRow> {
    use ambre_chrome::ShellRow;
    let ShellReach {
        theme_ctl,
        theme_sig,
        to_logic,
        toasts,
        settings_open,
        home,
    } = reach;
    let theme_ctl = StoredValue::new_local(theme_ctl);
    let to_logic = StoredValue::new_local(to_logic);
    Callback::new(move |row| match row {
        ShellRow::ShowPanel => ambre_chrome::show_panel(),
        ShellRow::BackToHome => home.run(()),
        ShellRow::DarkTheme => theme_ctl.with_value(|ctl| {
            to_logic.with_value(|outbox| toggle_theme(ctl, theme_sig, outbox, toasts));
        }),
        ShellRow::Settings => settings_open.set(ambre_chrome::Openness::Open),
        ShellRow::SignOut => to_logic.with_value(sign_out),
    })
}

/// The file entries of the Ambre menu of a page of `kind`, after the shared
/// chrome mockup (`CHROME-296`). A Murmure page keeps the menu of its own
/// mockup, so it declares none.
pub(crate) fn file_menu(kind: DocType) -> Option<&'static ambre_chrome::commands::FileMenu> {
    match kind {
        DocType::Toile => Some(&toile_chrome::FILE_MENU),
        DocType::Prose => Some(&ambre_prose::commands::FILE_MENU),
        DocType::Trame => Some(&trame_chrome::FILE_MENU),
        DocType::Murmure | DocType::Settings => None,
    }
}

/// The creation bar of a page of `kind`: the one shared bar, over the table of
/// that application (`CHROME-152`, `CHROME-153`). The board arms its tools
/// through it. Prose writes text as its one mode, so the bar marks it current;
/// Trame has no mode, and marks none (`CHROME-287`). A page with no creation
/// command lays out none.
pub(crate) fn creation_bar(
    kind: DocType,
    tool: RwSignal<ambre_toile::ui::Tool>,
    on_command: Callback<StaticKey<Commands>>,
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> AnyView {
    let (resolve, mode): (
        fn(&ambre_chrome::commands::Command) -> Option<icondata::Icon>,
        _,
    ) = match kind {
        DocType::Toile => {
            return view! { <toile_chrome::ToolPalette active=tool cover=cover on_command=on_command /> }
                .into_any();
        }
        DocType::Prose => (
            ambre_prose::chrome::icon_of,
            Some(ambre_prose::chrome::creation_mode()),
        ),
        DocType::Trame => (trame_chrome::icon_of, None),
        DocType::Murmure | DocType::Settings => return ().into_any(),
    };
    view! {
        <ambre_chrome::CreationBar
            table=palette_table(kind)
            resolve=resolve
            on_command=on_command
            cover=cover
            armed=mode.map(|id| Signal::stored(Some(id)))
        />
    }
    .into_any()
}

/// What the phone surfaces of a document page read.
pub(crate) struct PhoneSurfaces {
    pub(crate) kind: DocType,
    pub(crate) selection: Signal<ambre_chrome::Selection>,
    pub(crate) sheet: RwSignal<ambre_chrome::PhoneSheet>,
    pub(crate) content: ambre_chrome::PanelContent,
    pub(crate) on_command: Callback<StaticKey<Commands>>,
    pub(crate) tool: RwSignal<ambre_toile::ui::Tool>,
    pub(crate) prose: ambre_prose::chrome::ProseSignals,
    pub(crate) prose_zoom: RwSignal<ambre_core::Scale<ambre_core::Doc, ambre_core::View>>,
    pub(crate) board_zoom: RwSignal<ambre_core::Scale<ambre_core::Board, ambre_core::View>>,
    pub(crate) quick: Option<Signal<Vec<ambre_chrome::QuickEntry>>>,
}

/// The insert button, the pinch chip, the Insert sheet and the quick sheet
/// of a phone (`CHROME-471` to `CHROME-475`). A caret of Prose holds the
/// focus as a selection does, since the text bar of Prose then shows. The
/// board arms a tool where its creation bar does. Trame shows its zoom in
/// its strip of tabs, so its page shows no pinch chip.
pub(crate) fn phone_surfaces(p: PhoneSurfaces) -> ViewFn {
    let PhoneSurfaces {
        kind,
        selection,
        sheet,
        content,
        on_command,
        tool,
        prose,
        prose_zoom,
        board_zoom,
        quick,
    } = p;
    let (run, pinch, focus) = match kind {
        DocType::Toile => (
            toile_chrome::creation_run(tool, Some(on_command)),
            Some(ViewFn::from(
                move || view! { <ambre_chrome::PinchZoom zoom=board_zoom /> },
            )),
            selection,
        ),
        DocType::Prose => (
            on_command,
            Some(ViewFn::from(move || {
                view! {
                    <ambre_prose::chrome::ProseModeChip signals=prose />
                    <ambre_chrome::PinchZoom zoom=prose_zoom />
                }
            })),
            Signal::derive(move || {
                if prose.caret.with(Option::is_some) {
                    ambre_chrome::Selection::Held
                } else {
                    selection.get()
                }
            }),
        ),
        DocType::Trame => (on_command, None, selection),
        DocType::Murmure | DocType::Settings => return ViewFn::from(|| ()),
    };
    ViewFn::from(move || {
        view! {
            <ambre_chrome::PhoneInsert
                focus=focus
                panel=sheet
                table=palette_table(kind)
                resolve=palette_icon(kind)
                run=run
                pinch=pinch.clone()
            />
            {quick.map(|entries| view! {
                <ambre_chrome::QuickSheet
                    focus=selection
                    panel=sheet
                    content=content
                    entries=entries
                    on_command=on_command
                />
            })}
        }
    })
}

/// The shell of a Murmure page: its channel list, its channel and its thread
/// (the Murmure layout spec). The pane names the region in focus, and the
/// command bar holds the channel header. No formula bar, tabs or status bar:
/// each row is absent.
#[component]
pub(crate) fn MurmureShell(
    /// The pane, the sidebar, and the channels this page opened.
    relay: MurmureRelay,
    /// Carries what the channel list asks of the Logic thread.
    send: Callback<ambre_murmure::message::LogicCommand>,
    /// The last invite into a space, whose link the toolbar shows
    /// (`SYNC-245`).
    invite_link: RwSignal<Option<InviteLink>>,
    /// Where the call bubble and the mark bar publish what they cover
    /// (`CHROME-171`).
    cover: RwSignal<ambre_client_core::cover::Cover>,
    /// Whether the sidebar shows its channels, as the account keeps it (the Murmure layout spec). Open
    /// and kept for the page when unset.
    #[prop(optional)]
    sidebar_open: Option<RwSignal<ambre_chrome::Openness>>,
    /// The side of the context panel, as the account keeps it. The call bubble avoids it while
    /// the member follows a presenter (the Murmure calls spec, section 3). The right side when
    /// unset.
    #[prop(optional)]
    panel_side: Option<Signal<ambre_client_core::PanelSide>>,
    /// The shared header.
    children: ChildrenFn,
) -> impl IntoView {
    let panel_side = panel_side.unwrap_or_else(|| Signal::stored(Default::default()));
    let pane = relay.pane;
    let sidebar_open = sidebar_open.unwrap_or_else(|| RwSignal::new(ambre_chrome::Openness::Open));
    // The page holds the call, and the header reads its phase (the Murmure calls spec).
    let call_phase = Signal::from(crate::call::phase());
    view! {
        <AppShell
            focus=Signal::derive(move || ambre_murmure::chrome::focus_of(pane.get()))
            panel_open=Signal::derive(move || ambre_murmure::chrome::panel_open(pane.get()))
            sidebar_open=sidebar_open
        >
            <Header slot>{children()}</Header>
            <Toolbar slot>
                <ChannelHeader pane=pane relay=relay>
                    <CallBar pane=pane phase=call_phase relay=relay />
                </ChannelHeader>
                <RingAlert relay=relay />
                <InviteControl relay=relay send=send />
                <MurmureInviteLink link=invite_link />
                <MessageSearch relay=relay send=send />
            </Toolbar>
            <Sidebar slot label=ambre_chrome::commands::tr!("Channels", "Canaux")>
                // The view stamps a creation: the Logic thread reads no clock.
                <SpaceList
                    relay=relay
                    send=send
                    now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
                />
                <ChannelList
                    relay=relay
                    send=send
                    in_call=Signal::derive(|| crate::call::where_from().get().map(|(channel, _)| channel))
                    now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
                />
                <PhoneTabs relay=relay />
            </Sidebar>
            // The controls of the channel's composer, over the foot of its
            // frame (the Murmure composer spec, the frame).
            <CanvasOverlay slot>
                // A filled call of a phone lays its round controls in place of the composer.
                <super::call_bar::PhoneCallControls pane=pane phase=call_phase relay=relay />
                <super::composer_bar::ComposerBar relay=relay region=ambre_murmure::Region::Channel />
                <super::composer_bar::CapLine relay=relay />
                <SpaceReady
                    relay=relay
                    send=send
                    now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
                />
            </CanvasOverlay>
            <Panel slot label=Signal::derive(move || ambre_murmure::chrome::panel_label(pane.get()).to_owned())>
                <Show
                    when=move || matches!(pane.get(), MurmurePane::Members { .. })
                    // The thread is a canvas of its own, in the panel's cell
                    // (the Murmure message list spec). Its header sits over
                    // it, and the controls of its composer over its foot.
                    // The host binds the canvas by id.
                    fallback=move || view! {
                        <ThreadHeader pane=pane relay=relay />
                        <div class="murmure-thread-body">
                            <CanvasCell id=crate::host::THREAD_CANVAS label=ambre_chrome::commands::tr!("Thread", "Fil") />
                            <super::composer_bar::ComposerBar relay=relay region=ambre_murmure::Region::Thread />
                        </div>
                    }
                >
                    <MemberList relay=relay send=send />
                </Show>
            </Panel>
        </AppShell>
        // The screen that creates or joins a space, outside the sidebar a phone hides.
        <SpaceScreen
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        // The view stamps the deletion: the Logic thread reads no clock.
        <DeleteConfirm
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <ChannelMentionConfirm
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <UnprovenThreadsConfirm relay=relay send=send />
        // The view stamps a reaction, as it stamps a deletion.
        <EmojiPicker
            relay=relay
            send=send
            now=Callback::new(|()| Instant::<Authored>::new(js_sys::Date::now() as u64))
        />
        <KeyList relay=relay />
        <CallFloat pane=pane phase=call_phase relay=relay cover=cover panel_side=panel_side />
        <FollowBanner relay=relay cover=cover />
        <MentionPanel relay=relay />
        <MarkBarPanel relay=relay cover=cover />
    }
}

/// The palette command of `kind`, which the search field of the header runs
/// (`CHROME-239`). Each application declares its own under the one palette
/// chord, so the shell finds it by that chord and names no id of it
/// (`ARCH-018`).
pub(crate) fn palette_command(kind: DocType) -> Option<&'static ambre_chrome::commands::Command> {
    palette_table(kind).iter().find(|c| {
        c.keybindings
            .contains(&ambre_chrome::commands::shared::PALETTE_CHORD)
    })
}

/// The header every application shares (`ambre-spec-shell.md` section 2).
/// It holds the Ambre menu, the name of the document and its sync state.
/// The field that opens the palette follows, then Share and the avatar menu.
/// The theme sits in the avatar menu and the about dialog in the Ambre menu.
/// The side of the panel sits in the header of the panel.
#[component]
fn ShellHeader(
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
    let limits = use_context::<super::LimitsContext>();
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
                            {move || ambre_chrome::avatar_initials(username.get().as_ref().map_or("", ambre_core::Validated::as_str))}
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
                <button
                    role="menuitem"
                    class="ambre-menu-item ambre-menu-settings"
                    aria-haspopup="dialog"
                    aria-keyshortcuts=super::header::SETTINGS_CHORD.to_string()
                    on:click=move |_| settings_open.set(ambre_chrome::Openness::Open)
                >
                    <Icon icon=icondata::LuSlidersVertical />
                    <span>{ambre_chrome::commands::tr!("Settings", "Param\u{e8}tres")}</span>
                    <ambre_chrome::Kbd binding=super::header::SETTINGS_CHORD />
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
fn expiry_chip(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let limits = use_context::<super::LimitsContext>();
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
    limits: Option<super::LimitsContext>,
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
    let limits = use_context::<super::LimitsContext>();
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
fn gone_card(
    docs: RwSignal<Vec<crate::landing::DocItem>>,
    current_doc: RwSignal<Option<Id<Document>>>,
) -> impl IntoView {
    let limits = use_context::<super::LimitsContext>();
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
        super::header::listen_to_file_chords(menu, on_command, shortcuts_open);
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
                    <super::header::FileRows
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
        {file_menu.map(|_| view! { <super::header::ShortcutsDialog open=shortcuts_open table=table /> })}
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
                            {ambre_chrome::avatar_initials(name)}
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

/// Perform the half of a followed link that leaves the board (`TOILE-065`,
/// `TOILE-114`). An address opens in a fresh tab with `noopener,noreferrer`, so
/// the page can neither reach back into this window nor learn where it came
/// from. The board itself never fetches it (`TOILE-110`). A document opens the
/// same way the launcher opens one, reloading only when the target's render kind
/// differs from the booted one.
fn follow_shell_nav(
    nav: toile_chrome::ShellNav,
    navigate: &impl Fn(&str, leptos_router::NavigateOptions),
    booted: ambre_bus::DocType,
) {
    match nav {
        toile_chrome::ShellNav::Url(url) => crate::host::open_address(&url),
        toile_chrome::ShellNav::Document {
            document_id,
            doc_type,
        } => {
            let path = crate::route::doc_path(doc_type, document_id);
            if crate::route::needs_reload(doc_type, booted) {
                if let Some(window) = web_sys::window() {
                    let _ = window.location().set_href(&path);
                }
            } else {
                navigate(&path, Default::default());
            }
        }
    }
}

/// The single root view, rendered inside `<Router>` so it can read the client
/// route. Renders the persistent chrome + canvas and overlays the landing on the
/// `/` route. The document binding (open/close, canvas swap, rAF gate) is driven
/// OUTSIDE this tree by the per-frame route poll (see `pre_frame` in `main`).
/// The canvas handle is `!Send`, and the `<Router>` subtree must be Send.
#[component]
#[expect(
    clippy::expect_used,
    reason = "`mount_shell` provides the wiring before it mounts the root"
)]
pub(crate) fn AppRoot() -> impl IntoView {
    let Wiring {
        to_logic,
        theme_ctl,
        account_settings,
        toile_toggles,
        style_state,
        toasts,
        username,
        docs,
        members,
        dev_mode,
        current_doc,
        filter_popover,
        filter_values,
        find_state,
        find_result,
        find_state_toile,
        find_result_toile,
        booted,
        prose_figures,
        prose_zoom,
        prose_signals,
        formula_ref,
        selection_ref,
        range_bar,
        sheet_setup,
        formula_text,
        formula_action,
        tofu_prompt,
        tofu_confirm,
        opened_file,
        keys,
        invite_role,
        invite_link,
        me,
        peers,
        gate,
        home,
        sel_stats,
        trame_locale,
        sel_stats_toile,
        present_toile,
        presenter_slide,
        presenter_notes,
        broadcasting_toile,
        following_toile,
        presenter_peer_toile,
        perf_snap,
        zoom,
        grid_look,
        board_zoom,
        ctx_scope,
        filter_active,
        toile_ctx_scope,
        toile_active_tool,
        toile_cursor,
        toile_style_model,
        toile_restyle,
        toile_place,
        toile_board,
        toile_float_bar,
        toile_quick_style,
        shell_cover,
        toile_comments,
        toile_deck,
        toile_dropped_file,
        toile_placed_embed,
        toile_set_link,
        toile_followed_link,
        sort_dialog,
        chrome_status,
        sheets,
        active_sheet,
        commands,
        toile_dialogs,
        trame_relay,
        toile_relay,
        murmure_relay,
    } = use_context::<Wiring>().expect("Wiring provided by mount_shell");

    // The reactive client route, used only to show/hide the landing overlay.
    let location = use_location();
    let is_landing = move || {
        matches!(
            route::parse(&location.pathname.get()),
            route::Route::Landing
        )
    };

    // Theme toggle drives only the button glyph; `theme_ctl` (canvas) and the
    // document `data-theme` (CSS custom properties) are the real switches.
    let theme_sig = RwSignal::new(theme_ctl.get());
    // A theme of the account another device chose moves the switches first;
    // the glyph then reads them again (`SETTINGS-012`).
    {
        let theme_ctl = theme_ctl.clone();
        Effect::new(move |_| {
            account_settings.track();
            theme_sig.set(theme_ctl.get());
        });
    }
    // The kind of the view this page booted, fixed per page load.
    let boot_is_toile = booted == DocType::Toile;
    let boot_is_prose = booted == DocType::Prose;
    let boot_is_murmure = booted == DocType::Murmure;
    let boot_is_trame = booted == DocType::Trame;

    // About modal. Every `Dialog` suspends the canvas rAF through the
    // `ModalHold` the shell provides, so no modal here wires the loop.
    let about_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);

    // Share modal. Opening it requests the current member list so the dialog
    // renders it; the relay fills `members` on the `DocumentMembers` response.
    let share_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let share_on_open = Callback::new({
        let to_logic = to_logic.clone();
        move |()| {
            if let Some(document_id) = current_doc.get_untracked() {
                to_logic.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::ListDocumentMembers { document_id },
                });
            }
        }
    });

    // Follow the outbound half of a link the board handed back (`toile-links`).
    // The board decided; this only performs, which is why nothing here reads a
    // target or writes one.
    {
        let navigate = leptos_router::hooks::use_navigate();
        Effect::new(move |_| {
            let Some(nav) = toile_followed_link.get() else {
                return;
            };
            toile_followed_link.set(None);
            follow_shell_nav(nav, &navigate, booted);
        });
    }
    // A Prose link followed with the modifier leaves through the same shell
    // path (`PROSE-UI-071`): the page hands the target over and never opens it.
    if boot_is_prose {
        let navigate = leptos_router::hooks::use_navigate();
        Effect::new(move |_| {
            let Some(url) = prose_signals.followed.get() else {
                return;
            };
            prose_signals.followed.set(None);
            follow_shell_nav(toile_chrome::ShellNav::Url(url), &navigate, booted);
        });
        // The link cursor over a link's text, the text cursor elsewhere
        // (`PROSE-UI-153`).
        Effect::new(move |_| {
            let cursor = match prose_signals.over_link.get() {
                ambre_prose::chrome::LinkHover::OverLink => "pointer",
                ambre_prose::chrome::LinkHover::Elsewhere => "text",
            };
            if let Some(doc) = web_sys::window().and_then(|w| w.document())
                && let Some(el) = doc.get_element_by_id(
                    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str(),
                )
                && let Some(html) = el.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = html.style().set_property("cursor", cursor);
            }
        });
    }

    // Invite form state: the typed invitee (email, or a bare username in dev
    // mode). The role to grant lives in `invite_role` (shared via `Wiring`, since
    // the two-phase TOFU invite dispatches phase 2 outside this component).
    let invitee_input = RwSignal::new(String::new());

    // Canvas right-click -> context menu (the launcher owns the listener since
    // the canvas is created by the AppShell).
    let ctx_menu = RwSignal::new(None::<ambre_core::Point<ambre_core::Px<ambre_core::Css>>>);
    // A Murmure right-click off any message opens nothing. Its menu holds
    // the actions of the message under the pointer (the Murmure message list
    // spec). The view names it before the browser's menu event.
    install_canvas_context_menu(
        ctx_menu,
        Signal::derive(move || {
            (boot_is_toile && present_toile.get().is_presenting())
                || (boot_is_murmure && murmure_relay.target.with(Option::is_none))
        }),
        // A long press or a key names the point of the menu itself.
        Signal::derive(move || {
            (boot_is_murmure
                && murmure_relay
                    .target
                    .with(|t| t.as_ref().is_some_and(|t| t.pressed.is_some())))
                || (boot_is_toile && toile_ctx_scope.with(|s| s.keyed.is_some()))
                || (boot_is_prose && prose_signals.menu.with(Option::is_some))
                || (boot_is_trame && ctx_scope.with(|s| s.keyed.is_some()))
        }),
    );
    if boot_is_prose {
        // A key opens the page menu at the caret, which the view names in its
        // canvas (`prose-clipboard`). The point lives as long as its menu.
        Effect::new(move |_| {
            if let Some(at) = prose_signals.menu.get() {
                ctx_menu.set(Some(
                    at.on_page(prose_signals.canvas_origin.get_untracked()),
                ));
            }
        });
        Effect::new(move |_| {
            if ctx_menu.with(Option::is_none) && prose_signals.menu.with_untracked(Option::is_some)
            {
                prose_signals.menu.set(None);
            }
        });
    }
    if boot_is_toile {
        // A key opens the board's menu at the point the view named in its
        // canvas (`toile-menus`), and the point lives as long as its menu.
        Effect::new(move |_| {
            let Some(at) = toile_ctx_scope.with(|s| s.keyed) else {
                return;
            };
            // The view names the point in its canvas, and the menu needs the
            // client's.
            if let Some(canvas) = leptos::prelude::document()
                .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(at.on_page(origin)));
            }
        });
        Effect::new(move |_| {
            let mut scope = toile_ctx_scope.get_untracked();
            if ctx_menu.with(Option::is_none) && scope.keyed.is_some() {
                scope.keyed = None;
                toile_ctx_scope.set(scope);
            }
        });
    }
    if boot_is_trame {
        // A key opens the grid menu at the point the view named in its canvas
        // (`trame-context-menu`), and the point lives as long as its menu.
        Effect::new(move |_| {
            let Some(at) = ctx_scope.with(|s| s.keyed) else {
                return;
            };
            if let Some(canvas) = leptos::prelude::document()
                .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(at.on_page(origin)));
            }
        });
        Effect::new(move |_| {
            let mut scope = ctx_scope.get_untracked();
            if ctx_menu.with(Option::is_none) && scope.keyed.is_some() {
                scope.keyed = None;
                ctx_scope.set(scope);
            }
        });
    }
    if boot_is_murmure {
        // A long press opens the same menu where the finger held, and a key
        // below the focused row. The view names that point in its canvas, and
        // the menu needs the client's.
        Effect::new(move |_| {
            let Some((target, pressed)) = murmure_relay
                .target
                .with(|t| t.as_ref().and_then(|t| Some((t.canvas, t.pressed?))))
            else {
                return;
            };
            if let Some(canvas) = leptos::prelude::document().get_element_by_id(target.as_str()) {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(pressed.on_page(origin)));
            }
        });
        // The target lives as long as its menu: once it closes, a palette
        // run of an action finds no message to act on.
        Effect::new(move |_| {
            if ctx_menu.with(Option::is_none) {
                murmure_relay.target.set(None);
            }
        });
    }
    // A file dropped on a board reaches the importer at the point it landed on
    // (`toile-import-export`). Same reason the listener lives here: the canvas
    // belongs to the AppShell, not to the view that paints into it.
    if boot_is_toile {
        install_board_file_drop(toile_dropped_file, toasts);
    }
    // A file dropped on a channel uploads for its draft
    // (`ambre-spec-murmure-attachments.md`).
    if boot_is_murmure {
        crate::platform::install_murmure_file_drop(murmure_relay);
    }

    // Toile cursor feedback (toile-tools): reflect the active tool on the
    // canvas element as a CSS cursor. That is crosshair while a creation
    // tool is armed, grab for Hand, arrow for Select. A pure function of the
    // shared active-tool signal, applied here in the chrome -- it never
    // touches the canvas render pass. Mounted only for a Toile board.
    if boot_is_toile {
        Effect::new(move |_| {
            // A position-dependent override wins: a directional resize or grab
            // cursor over a selection edge or corner, or during a transform.
            // Otherwise the cursor is the pure function of the active tool.
            let cursor = toile_cursor
                .get()
                .unwrap_or_else(|| ambre_toile::ui::palette::cursor_css(toile_active_tool.get()));
            if let Some(doc) = web_sys::window().and_then(|w| w.document())
                && let Some(el) = doc.get_element_by_id(
                    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str(),
                )
                && let Some(html) = el.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = html.style().set_property("cursor", cursor.as_str());
            }
        });
    }

    // Every trigger shares one command path: toolbar, selection bar, context
    // menu, palette. The booted application's handler says what an id means,
    // and the shell performs the answer (`ARCH-018`). `Callback` is
    // `Copy`, so it is handed to each app-chrome component below.
    let palette_open = commands.palette_open;
    let seal_open = commands.seal_open;
    let seal_refusal = commands.seal_refusal;
    let on_command = Callback::new({
        let commands = commands.clone();
        move |id: StaticKey<Commands>| commands.run(id)
    });
    // The entries the booted application adds to the palette: the channels
    // of a Murmure page, none for the others.
    let murmure = commands.handler.murmure();
    let palette_entries = Signal::derive(move || {
        murmure
            .map(|h| h.relay.palette_entries().get())
            .unwrap_or_default()
    });
    let on_palette_entry = Callback::new(move |key: ambre_chrome::PaletteKey| {
        if let Some(h) = murmure {
            h.choose(key);
        }
    });
    // The rows of the shell the palette lists after the table (`CHROME-008`).
    let on_shell_row = shell_row_sink(ShellReach {
        theme_ctl: theme_ctl.clone(),
        theme_sig,
        to_logic: to_logic.clone(),
        toasts,
        settings_open,
        home: Callback::new({
            let navigate = leptos_router::hooks::use_navigate();
            move |()| navigate("/", Default::default())
        }),
    });

    // A panel's intent becomes its application's command in that application's
    // crate (`ARCH-018`). The shell only sends it to the routed document.
    let trame = {
        let commands = commands.clone();
        move |intent: trame_chrome::TrameIntent| commands.send(trame_relay.command(intent))
    };
    let toile = {
        let commands = commands.clone();
        move |intent: toile_chrome::ToileIntent| {
            if let Some(command) = toile_relay.command(intent) {
                commands.send(command);
            }
        }
    };
    use toile_chrome::ToileIntent;
    use trame_chrome::TrameIntent;
    let on_style = Callback::new({
        let trame = trame.clone();
        move |patch| trame(TrameIntent::Style(patch))
    });
    let on_filter_apply = Callback::new({
        let trame = trame.clone();
        move |kind| trame(TrameIntent::Filter(kind))
    });
    let on_sort_apply = Callback::new({
        let trame = trame.clone();
        move |req| trame(TrameIntent::Sort(req))
    });
    let on_find = Callback::new({
        let trame = trame.clone();
        move |q| trame(TrameIntent::Find(q))
    });
    let on_find_toile = Callback::new({
        let toile = toile.clone();
        move |q| toile(ToileIntent::Find(q))
    });
    let on_present_intent = Callback::new({
        let toile = toile.clone();
        move |intent| toile(ToileIntent::Present(intent))
    });
    let on_replace = Callback::new({
        let trame = trame.clone();
        move |r| trame(TrameIntent::Replace(r))
    });
    let on_replace_all = Callback::new({
        let trame = trame.clone();
        move |r| trame(TrameIntent::ReplaceAll(r))
    });
    let on_sheet_activate = Callback::new({
        let trame = trame.clone();
        move |id| trame(TrameIntent::ActivateSheet(id))
    });
    let on_sheet_create = Callback::new({
        let trame = trame.clone();
        move |()| trame(TrameIntent::CreateSheet)
    });
    let on_sheet_rename = Callback::new({
        let trame = trame.clone();
        move |(id, name)| trame(TrameIntent::RenameSheet(id, name))
    });
    let on_sheet_delete = Callback::new({
        let trame = trame.clone();
        move |id| trame(TrameIntent::DeleteSheet(id))
    });
    let on_sheet_reorder = Callback::new(move |req| trame(TrameIntent::ReorderSheet(req)));

    // The menu layout follows the right-click scope the view published
    // (`trame-context-menu`). A cell right-click gets the full menu, a header the
    // header-scoped one (no clipboard / merge). A Toile board builds its menu
    // from the selection scope the canvas view publishes (`toile-menus`); a Trame
    // sheet from the cell/header scope (`trame-context-menu`). Both return
    // `ambre_chrome::MenuEntry` rows, so one `<ContextMenu>` renders either.
    let ctx_entries = Memo::new(move |_| {
        if boot_is_toile {
            toile_chrome::context_entries_for(&toile_ctx_scope.get())
        } else if boot_is_prose {
            // The rows and the note follow whether text is selected
            // (`CHROME-214`, `CHROME-355`).
            ambre_prose::chrome::context_entries(if prose_signals.toolbar.with(|t| t.visible()) {
                ambre_prose::chrome::MenuSelection::Text
            } else {
                ambre_prose::chrome::MenuSelection::Caret
            })
        } else if boot_is_murmure {
            murmure_relay.menu_entries().get()
        } else {
            trame_chrome::context_entries_for(ctx_scope.get().scope, filter_active.get())
        }
    });

    // Per-slot sender clones. Each slot's children is a `Fn`, so it captures its
    // own clone and re-clones inside the handler rather than moving the sender
    // out. Moving it out would make the children `FnOnce`.
    let tx_invite = to_logic.clone();
    // Every command a member row issues, stamped with a request id on its way
    // to the worker. A `Callback` is `Copy`, so each row of the `<For>` holds it.
    let member_send = Callback::new({
        let tx = to_logic.clone();
        move |cmd| {
            tx.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd,
            });
        }
    });
    // The theme entry of the avatar menu of the home, as the header's.
    let home_theme = {
        let theme_ctl = StoredValue::new_local(theme_ctl.clone());
        let to_logic = StoredValue::new_local(to_logic.clone());
        Callback::new(move |()| {
            theme_ctl.with_value(|ctl| {
                to_logic.with_value(|outbox| toggle_theme(ctl, theme_sig, outbox, toasts));
            });
        })
    };
    let landing_signals = LandingSignals {
        docs,
        username,
        dev_mode,
        booted,
        toasts,
        opened_file,
        keys,
        gate,
        home: crate::home::HomeWiring {
            state: home,
            murmure: murmure_relay,
            me,
            members,
            theme: theme_sig,
            on_theme: home_theme,
            settings_open,
            about_open,
            table: palette_table(booted),
        },
    };
    let landing_tx = to_logic.clone();

    // The context panel of a document page: one frame for Prose, Trame and
    // Toile, its view state kept on this device (`ambre-spec-shell.md`
    // section 2). Murmure lays out no context panel.
    let panel_prefs = (!boot_is_murmure)
        .then(|| super::panel::panel_prefs(booted, account_settings, to_logic.clone()));
    // The ruler of this user follows the account, and boots from the word
    // this device kept (`features/ambre-spec-prose-ruler.md section 3`).
    if boot_is_prose {
        super::prose_status::bind_ruler(
            prose_signals.ruler_shown,
            account_settings,
            to_logic.clone(),
        );
    }
    // Whether the document holds a selection, as each application publishes
    // it. A lone cell of a sheet is the cursor, not a selection, as the
    // mockup's panel names it (`CHROME-268`).
    let selection = Signal::derive(move || {
        let held = if boot_is_prose {
            prose_signals.toolbar.with(|bar| bar.anchor.is_some())
        } else if boot_is_trame {
            selection_ref.with(|sel| sel.cells.get() > 1)
        } else if boot_is_toile {
            sel_stats_toile.with(|sel| sel.is_some_and(|s| s.selected().get() > 0))
        } else {
            false
        };
        if held {
            ambre_chrome::Selection::Held
        } else {
            ambre_chrome::Selection::Empty
        }
    });
    let properties = panel_prefs.map(|prefs| (selection, prefs.fold));
    let panel_content = if boot_is_toile {
        toile_chrome::toile_panel(toile_chrome::ToilePanelSignals {
            model: toile_style_model,
            scope: toile_ctx_scope,
            on_command,
            restyle: toile_restyle,
            place: toile_place,
            board: toile_board,
            deck: toile_deck,
            stats: sel_stats_toile,
        })
    } else if boot_is_prose {
        ambre_prose::chrome::prose_panel(prose_signals)
    } else if boot_is_trame {
        trame_chrome::trame_panel(trame_chrome::TramePanelSignals {
            style: style_state,
            theme: theme_sig,
            on_command,
            on_style,
            selection: selection_ref,
            sheet: sheet_setup,
            sheets,
            active_sheet,
            on_rename: on_sheet_rename,
        })
    } else {
        ambre_chrome::PanelContent::empty()
    };

    // On a phone the three applications hold their panel back until a
    // request opens its sheet (`CHROME-459`, `CHROME-470`). Prose keeps the
    // sheet among its signals, which its page commands read.
    let phone_sheet = if boot_is_prose {
        prose_signals.sheet
    } else {
        RwSignal::new(ambre_chrome::PhoneSheet::Closed)
    };
    let phone_surfaces = phone_surfaces(PhoneSurfaces {
        kind: booted,
        selection,
        sheet: phone_sheet,
        content: panel_content,
        on_command,
        tool: toile_active_tool,
        prose: prose_signals,
        prose_zoom,
        board_zoom,
        quick: if boot_is_trame {
            Some(trame_chrome::quick_entries(style_state))
        } else if boot_is_toile {
            Some(toile_chrome::quick_entries(
                toile_float_bar,
                toile_style_model,
            ))
        } else {
            None
        },
    });

    // The phone sheet of the context menu names the selection as the
    // panel does (`CHROME-359`). Murmure lays out no panel, and its menu no
    // head.
    let ctx_title = (!boot_is_murmure).then_some(panel_content.title);
    let ctx_count = (!boot_is_murmure).then_some(panel_content.subtitle);

    // The rows of the Ambre menu the page holds unavailable: the undo and the
    // redo of a board report what the Logic thread holds (`UNDO-006`).
    let ambre_menu_disabled = Signal::derive(move || {
        if !boot_is_toile {
            return Vec::new();
        }
        let off = |a: RwSignal<ambre_chrome::Availability>| {
            a.get() == ambre_chrome::Availability::Disabled
        };
        [
            (toile_chrome::UNDO, toile_toggles.undo_enabled),
            (toile_chrome::REDO, toile_toggles.redo_enabled),
        ]
        .into_iter()
        .filter(|(_, a)| off(*a))
        .map(|(id, _)| id)
        .collect()
    });
    let header = {
        let theme_ctl = theme_ctl.clone();
        let header_tx = to_logic.clone();
        move || {
            view! {
                <ShellHeader
                    theme_ctl=theme_ctl.clone()
                    to_logic=header_tx.clone()
                    theme_sig=theme_sig
                    toasts=toasts
                    chrome_status=chrome_status
                    current_doc=current_doc
                    share_open=share_open
                    about_open=about_open
                    settings_open=settings_open
                    username=username
                    me=me
                    peers=peers
                    members=members
                    docs=docs
                    palette=palette_command(booted)
                    table=palette_table(booted)
                    on_command=on_command
                    disabled=ambre_menu_disabled
                    booted=booted
                    properties=properties
                />
            }
        }
    };
    // A Murmure page lays out its channel list, its channel and its thread
    // (the Murmure layout spec). It has no formula bar, tabs or status bar.
    let shell = if boot_is_murmure {
        let send = super::commands::murmure_send(to_logic.clone());
        let sidebar_open = super::panel::sidebar_fold(account_settings, to_logic.clone());
        let panel_side = Signal::derive(move || {
            account_settings
                .get()
                .map(|settings| settings.panel_side)
                .unwrap_or_default()
        });
        view! {
            <MurmureShell
                relay=murmure_relay
                send=send
                invite_link=invite_link
                cover=shell_cover
                sidebar_open=sidebar_open
                panel_side=panel_side
            >
                {header.clone()}
            </MurmureShell>
        }
        .into_any()
    } else {
        view! {
        <AppShell rows=shell_rows(booted)>
            <Header slot>{header.clone()}</Header>
            <ContextRegion slot>
                // A board that presents shows no editing surface.
                {panel_prefs.map(|prefs| view! {
                    <Show when=move || !(boot_is_toile && present_toile.get().is_presenting())>
                        <ambre_chrome::ContextPanel
                            prefs=prefs
                            title=panel_content.title
                            subtitle=panel_content.subtitle
                            sections=panel_content.sections
                            cover=shell_cover
                            sheet=Some(phone_sheet)
                            lead=sheet_lead()
                        />
                    </Show>
                })}
            </ContextRegion>
            // The creation bar floats inside the content cell, so a panel
            // docked to either side covers none of it (`CHROME-153`). A board
            // that presents shows none.
            <CanvasOverlay slot>
                {if boot_is_toile {
                    let phone_surfaces = phone_surfaces.clone();
                    view! {
                        <toile_chrome::EditingSurfaces present=present_toile>
                            {creation_bar(booted, toile_active_tool, on_command, shell_cover)}
                            {phone_surfaces.run()}
                        </toile_chrome::EditingSurfaces>
                    }
                    .into_any()
                } else {
                    view! {
                        {creation_bar(booted, toile_active_tool, on_command, shell_cover)}
                        {phone_surfaces.run()}
                    }
                    .into_any()
                }}
            </CanvasOverlay>
            // Each application lays out its own rows (`CHROME-199`). The formula
            // bar is Trame's alone, and its sheet tabs sit in the status bar. No
            // document page lays out a command bar (`CHROME-159`, `CHROME-160`):
            // the slot stays empty, and the row is absent.
            <Toolbar slot>""</Toolbar>
            <FormulaBar slot>
                {boot_is_trame.then(|| view! {
                    <trame_chrome::FormulaBar
                        cell_ref=formula_ref
                        content=formula_text
                        on_action=Callback::new(move |action| formula_action.set(Some(action)))
                        locale=trame_locale
                    />
                })}
            </FormulaBar>
            <StatusBar slot>
                {if boot_is_prose {
                    // The five figures of the Prose document
                    // (`PROSE-FEAT-040`), in the shared status band.
                    view! { <ProseFigures figures=prose_figures zoom=prose_zoom signals=prose_signals /> }.into_any()
                } else if boot_is_toile {
                    // Toile selection status bar: count/bounds + shared
                    // zoom & fps chips, styled identically to Trame's band.
                    view! {
                        <toile_chrome::StatusBar
                            stats=sel_stats_toile
                            perf=perf_snap
                            zoom=board_zoom
                            board=toile_board
                            on_command=on_command
                        />
                    }
                    .into_any()
                } else {
                    view! {
                        // The sheet tabs sit in the band, before the
                        // zoom (`CHROME-162`).
                        <trame_chrome::StatusBar
                            stats=sel_stats
                            zoom=zoom
                            look=grid_look
                            locale=trame_locale
                            on_command=on_command
                            tabs=move || view! {
                                <trame_chrome::SheetTabs
                                    sheets=sheets
                                    active=active_sheet
                                    on_activate=on_sheet_activate
                                    on_create=on_sheet_create
                                    on_rename=on_sheet_rename
                                    on_delete=on_sheet_delete
                                    on_reorder=on_sheet_reorder
                                />
                            }
                        />
                    }
                    .into_any()
                }}
            </StatusBar>
        </AppShell>
        }
        .into_any()
    };

    view! {
        {shell}

        <ambre_chrome::PassphraseDialog
            open=seal_open
            intent=ambre_chrome::PassphraseIntent::Seal
            weakness=seal_refusal
            on_submit=Callback::new({
                // The application wraps the passphrase in its sealed-save
                // command, and nothing else holds it (`ARCH-004`).
                let commands = commands.clone();
                move |passphrase: ambre_core::Confidential<ambre_core::Passphrase>| commands.seal(passphrase)
            })
        />

        <super::settings_dialog::SettingsDialog open=settings_open theme_sig=theme_sig to_logic=to_logic.clone() panel_side=panel_prefs.map(|prefs| prefs.side) />

        // A row of Export whose label ends on an ellipsis asks its options
        // here first (`CHROME-303`).
        <ambre_chrome::OptionsDialog
            ask=commands.options
            on_answer=Callback::new({
                let commands = commands.clone();
                move |command: AppCommand| commands.answer(command)
            })
        />

        <Dialog open=about_open class={StaticKey::<ambre_core::CssClasses>::new("ambre-about")}>
            <div class="ambre-about-panel">
                <h2>"Ambre"</h2>
                <p>{ambre_chrome::commands::tr!("Collaborative office suite, 100% Rust, E2EE encrypted.", "Suite bureautique collaborative, 100\u{a0}% Rust, chiffr\u{e9}e de bout en bout.")}</p>
                <div class="ambre-dialog-actions">
                    <button on:click=move |_| about_open.set(ambre_chrome::Openness::Closed)>{ambre_chrome::commands::tr!("Close", "Fermer")}</button>
                </div>
            </div>
        </Dialog>

        <Dialog
            open=share_open
            on_open=share_on_open
            class={StaticKey::<ambre_core::CssClasses>::new("ambre-share")}
        >
            <div class="ambre-share-panel">
                <h2>{ambre_chrome::commands::tr!("Share document", "Partager le document")}</h2>

                // Current members.
                <ShareMembers
                    members=members
                    me=me
                    current_doc=current_doc
                    send=member_send
                />

                // The link of the last invite, to send to the invitee.
                <ShareInviteLink link=invite_link current_doc=current_doc />

                // Invite a new collaborator.
                <form
                    class="ambre-share-invite"
                    on:submit={
                        let tx = tx_invite.clone();
                        move |ev| {
                            ev.prevent_default();
                            let Some(document_id) = current_doc.get_untracked() else {
                                return;
                            };
                            let raw = invitee_input.get_untracked();
                            let raw = raw.trim();
                            if raw.is_empty() {
                                return;
                            }
                            // Dev convention: a bare username maps to the
                            // deterministic `<username>@dev.local` email the dev
                            // login assigns (server resolves invitees by email).
                            let invitee_email = if dev_mode
                                .get_untracked()
                                .is_some_and(landing::SignInMode::is_dev)
                                && !raw.contains('@')
                            {
                                ambre_bus::Email::new(format!("{raw}@dev.local"))
                            } else {
                                ambre_bus::Email::from(raw)
                            };
                            // TOFU phase 1 (`ambre-spec-key-verification.md`): fetch the
                            // invitee's key + fingerprint without wrapping. The role
                            // is kept in `invite_role`; the relay dispatches phase 2
                            // (the actual share) once the trust decision is made.
                            let sent = tx.send(LogicCommand::Rest {
                                id: ambre_bus::next_request(),
                                cmd: RestCommand::FetchInviteeKey {
                                    document_id,
                                    invitee_email,
                                },
                            });
                            // A refused invite keeps the address typed, so the
                            // user can send it again (`BUS-018`).
                            if sent.accepted() {
                                invitee_input.set(String::new());
                            }
                        }
                    }
                >
                    <input
                        r#type="text"
                        class="ambre-share-input"
                        aria-label=ambre_chrome::commands::tr!("Invitee", "Invit\u{e9}")
                        placeholder=move || {
                            if dev_mode.get().is_some_and(landing::SignInMode::is_dev) {
                                "username or email"
                            } else {
                                "user@example.com"
                            }
                        }
                        prop:value=move || invitee_input.get()
                        on:input=move |ev| invitee_input.set(event_target_value(&ev))
                    />
                    <select
                        aria-label=ambre_chrome::commands::tr!("Role", "R\u{f4}le")
                        on:change=move |ev| {
                            if let Ok(role) = event_target_value(&ev).parse::<Role>() {
                                invite_role.set(role);
                            }
                        }
                    >
                        <option value="editor" selected=true>{ambre_chrome::commands::tr!("Editor", "\u{c9}diteur")}</option>
                        <option value="viewer">{ambre_chrome::commands::tr!("Viewer", "Lecteur")}</option>
                        <option value="owner">{ambre_chrome::commands::tr!("Owner", "Propri\u{e9}taire")}</option>
                    </select>
                    <button r#type="submit">{ambre_chrome::commands::tr!("Invite", "Inviter")}</button>
                </form>

                <div class="ambre-dialog-actions">
                    <button on:click=move |_| share_open.set(ambre_chrome::Openness::Closed)>{ambre_chrome::commands::tr!("Close", "Fermer")}</button>
                </div>
            </div>
        </Dialog>

        // Toile's choosers: a web embed, a document embed and a link. The
        // launcher lends the document list it alone holds (`ARCH-018`).
        <toile_chrome::ToileChoosers
            dialogs=toile_dialogs
            docs=Signal::derive(move || {
                docs.get()
                    .into_iter()
                    .map(|d| toile_chrome::DocChoice {
                        document_id: d.document_id,
                        doc_type: d.doc_type,
                        name: d.name,
                    })
                    .collect::<Vec<_>>()
            })
            here=current_doc
            deck=toile_deck
            placed=toile_placed_embed
            set_link=toile_set_link
        />

        // Key verification (`ambre-spec-key-verification.md`): a modal for a
        // new or a changed key. The relay pins and dispatches what it confirms.
        <crate::tofu::TofuDialog prompt=tofu_prompt confirmed=tofu_confirm />

        <ContextMenu pos=ctx_menu entries=ctx_entries on_command=on_command title=ctx_title count=ctx_count />

        // Shared filter popover (`trame-shared-filter`), under the active column.
        <trame_chrome::FilterPopover
            state=filter_popover
            values=filter_values
            on_apply=on_filter_apply
            on_command=on_command
        />

        // The command palette (`CHROME-008`): every command the booted
        // application declares, searchable, whether or not a menu shows it. One
        // overlay for both, fed by the app's own table. Murmure lists its
        // channels before its commands (the Murmure keyboard spec).
        <ambre_chrome::CommandPalette
            open=palette_open
            table=palette_table(booted)
            icon=palette_icon(booted)
            on_command=on_command
            entries=palette_entries
            on_entry=on_palette_entry
            shell=palette_shell(booted)
            on_shell=on_shell_row
        />
        // Find panel, pinned top-right. Trame ships `trame-find-replace`;
        // Toile ships a find-only panel (`toile-find`). The booted app kind
        // is fixed per page load, so exactly one is mounted.
        {(!boot_is_toile).then(|| view! {
            <trame_chrome::FindReplace
                state=find_state
                result=find_result
                on_find=on_find
                on_replace=on_replace
                on_replace_all=on_replace_all
            />
        })}
        {boot_is_toile.then(|| view! {
            <toile_chrome::FindPanel
                state=find_state_toile
                result=find_result_toile
                on_find=on_find_toile
            />
        })}
        // Toile presenter overlay panel (toile-presentation): speaker notes +
        // navigation, shown while presentation mode is active. Visibility is
        // driven by the `present_toile` signal (mirrored from PresentModeChanged);
        // the slide payload feeds the counter + notes editor.
        {boot_is_toile.then(|| view! {
            <toile_chrome::PresenterPanel
                open=present_toile
                slide=presenter_slide
                notes=presenter_notes
                broadcasting=broadcasting_toile
                following=following_toile
                presenter_peer=presenter_peer_toile
                on_intent=on_present_intent
            />
        })}
        // Toile content-anchored floating selection toolbar (toile-styles): follows
        // the selection as the board pans/zooms (the canvas view republishes its
        // client anchor into `toile_float_bar` each frame). Its command buttons
        // reuse the shared `on_command` path, a strict subset of the context menu.
        // The style controls (fill, text colour, font, size, bold, italic) seed from
        // the inspector `toile_style_model`. They write single-field `StyleEdit`
        // edits the view turns into a live-based `RestyleElements` over the
        // selection.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <toile_chrome::SelectionToolbar
                    bar=toile_float_bar
                    cover=shell_cover
                    model=toile_style_model
                    on_command=on_command
                    on_style=Callback::new(move |s: toile_chrome::StyleEdit| {
                        toile_quick_style.set(Some(s))
                    })
                />
            </toile_chrome::EditingSurfaces>
        })}

        // Toile comments (`toile-comments`): the board-wide thread list with the
        // one thread it shows whole, and the composer the comment tool opens
        // where the user clicked. Both hold nothing of their own
        // (`TOILE-UI-023`). They render what the canvas view read back from the
        // board, and hand every action to it as one intent.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <toile_chrome::CommentsPanel
                    state=toile_comments.panel
                    list=toile_comments.list
                    open=toile_comments.open
                    on_intent=Callback::new(move |i: toile_chrome::CommentIntent| {
                        toile_comments.intent.set(Some(i))
                    })
                />
                <toile_chrome::CommentComposer
                    draft=toile_comments.draft
                    on_intent=Callback::new(move |i: toile_chrome::CommentIntent| {
                        toile_comments.intent.set(Some(i))
                    })
                />
            </toile_chrome::EditingSurfaces>
        })}

        // The Trame range bar over a selection of two cells or more
        // (`CHROME-246`): the shared format bar, at the anchor the view
        // publishes.
        {boot_is_trame.then(|| view! {
            <trame_chrome::RangeBar
                anchor=range_bar
                style=style_state
                theme=theme_sig
                on_command=on_command
                on_style=on_style
            />
        })}

        // Prose annotations: the comment panel and the suggestion popover,
        // both DOM chrome (`PROSE-UI-050`, `PROSE-UI-052`).
        {boot_is_prose.then(|| view! {
            <ambre_prose::chrome::ProseCommentsPanel signals=prose_signals />
            <ambre_prose::chrome::ProseSuggestionPopover signals=prose_signals />
            <ambre_prose::chrome::ProseSpellingPopover signals=prose_signals />
            <ambre_prose::chrome::ProseGoChip signals=prose_signals />
            <ambre_prose::chrome::ProseFormatBar signals=prose_signals cover=shell_cover />
            <ambre_prose::chrome::ProseSlashMenu signals=prose_signals />
            <ambre_prose::chrome::ProseRuler signals=prose_signals />
            <ambre_prose::chrome::ProseTextBar signals=prose_signals />
        })}

        // The deck panel (`toile-presentation`): the surface that adds a frame
        // to the presentation, reorders it and removes it (`TOILE-FEAT-026`).
        // It holds no order of its own. It renders the frames the canvas view
        // read back from the board, and hands each edit to it as one intent.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <toile_chrome::DeckPanel
                    state=toile_deck.panel
                    view=toile_deck.view
                    on_intent=Callback::new(move |i: toile_chrome::DeckIntent| {
                        toile_deck.intent.set(Some(i))
                    })
                />
            </toile_chrome::EditingSurfaces>
        })}

        // Multi-column sort dialog (`trame-sort`), from "Sort range...".
        <trame_chrome::SortDialog state=sort_dialog on_apply=on_sort_apply />

        // Live-region toast host (announces transient messages politely).
        <ToastHost toasts=toasts />

        // Document-loading overlay (`-chrome.md` 2.G): covers the canvas while a
        // freshly opened document hydrates (snapshot fetch + decrypt), dismissed
        // on `UiEvent::DocumentReady`. Reuses the boot loader's spinner visual.
        // Never shown on the landing route -- `hydrating` is cleared there.
        <Show when=move || chrome_status.get().hydrating>
            <div class="ambre-doc-loading">
                <div class="spinner"></div>
                <p>{ambre_chrome::commands::tr!("Loading...", "Chargement...")}</p>
            </div>
        </Show>

        {gone_card(docs, current_doc)}

        // Landing overlay, shown on `/` over the (frozen, hidden) canvas.
        <Show when=is_landing>
            {
                let landing_tx = landing_tx.clone();
                move || landing::landing_view(landing_signals, landing_tx.clone())
            }
        </Show>
    }
}

/// Copy or cut from a menu: focus the text pipe and ask the browser to fire
/// the `copy`/`cut` DOM event the host listeners service. They write every
/// format the active view offers.
pub(super) fn exec_clipboard(write: ClipboardWrite) {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Ok(Some(ta)) = doc.query_selector(".ambre-input")
            && let Some(el) = ta.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = el.focus();
        }
        let cmd = match write {
            ClipboardWrite::Copy => "copy",
            ClipboardWrite::Cut => "cut",
        };
        if let Ok(html_doc) = doc.dyn_into::<web_sys::HtmlDocument>() {
            let _ = html_doc.exec_command(cmd);
        }
    }
}

/// Paste from a menu. `execCommand("paste")` is blocked by browsers, so read
/// the OS clipboard via the async Clipboard API, allowed in this click
/// gesture. The read is decoded and handed to the host, which routes it to the
/// active view through the same ladder as Ctrl+V (`UI-THREAD-024`,
/// `UI-THREAD-025`). A `Plain` form keeps the text alone (`PROSE-UI-227`).
pub(super) fn read_clipboard(
    paste_tx: ambre_bus::conduit::Sender<crate::host::ClipboardPaste>,
    toasts: Toasts,
    form: PasteForm,
) {
    let clipboard = web_sys::window().map(|w| w.navigator().clipboard());
    // `navigator.clipboard` is undefined outside a secure context, such as
    // http:// on a LAN IP. There the entry cannot read at all, so tell the
    // user instead of failing silently.
    let available = clipboard
        .as_ref()
        .map(|c| {
            let v: &wasm_bindgen::JsValue = c.as_ref();
            !v.is_undefined() && !v.is_null()
        })
        .unwrap_or(false);
    if let Some(clipboard) = clipboard.filter(|_| available) {
        // Call `read()` synchronously, still inside the click's user gesture:
        // Firefox shows its mandatory "paste" confirmation right away instead
        // of deferring it to the next click.
        let read_promise = clipboard.read();
        wasm_bindgen_futures::spawn_local(paste_from_clipboard(
            read_promise,
            clipboard,
            paste_tx,
            toasts,
            form,
        ));
    } else {
        toasts.warning(ambre_chrome::commands::tr!(
            "Clipboard unavailable here (needs HTTPS); use Ctrl+V to paste",
            "Presse-papiers indisponible ici (HTTPS requis)\u{a0}; collez avec Ctrl+V"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_mount::mount_owned;
    use super::*;
    use wasm_bindgen_test::wasm_bindgen_test;

    /// `CHROME-486`, `CHROME-487`, then `CHROME-479`, `CHROME-480` and
    /// `CHROME-485`.
    /// Under a retention, a failed open of a listed document past its expiry
    /// shows the card of its expiry and its date. A document never listed
    /// names the retention among the causes. A listed document shows
    /// its expiry beside the sync state, in days inside the window. With no
    /// limit, the header shows none.
    #[wasm_bindgen_test]
    async fn the_header_and_a_failed_open_name_the_expiry() {
        let now = js_sys::Date::now() as u64;
        let day = 86_400_000_u64;
        let gone = Id::<Document>::mint();
        let open = Id::<Document>::mint();
        let item = |document_id, expires: u64| crate::landing::DocItem {
            document_id,
            doc_type: DocType::Prose,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap()),
            updated_at: None,
            member_count: ambre_core::Count::<ambre_core::Members>::ONE,
            role: ambre_core::Role::Owner,
            owner: None,
            expires_at: Some(ambre_core::Instant::<ambre_core::Relayed>::new(expires)),
        };
        let docs = RwSignal::new(vec![
            item(gone, now - day),
            item(open, now + 3 * day - 60_000),
        ]);
        let current = RwSignal::new(Some(gone));
        let limits = RwSignal::new(ambre_bus::InstanceLimits {
            cap: None,
            retention: Some(ambre_core::TimeSpan::<ambre_core::Sec>::new(30 * 86_400)),
        });
        let gone_sig = RwSignal::new(Some(gone));
        let container = document().create_element("div").unwrap();
        document().body().unwrap().append_child(&container).unwrap();
        let target: web_sys::HtmlElement = container.clone().dyn_into().unwrap();
        let _mounted = mount_owned(target, move || {
            provide_context(super::super::LimitsContext {
                limits,
                gone: gone_sig,
            });
            view! { {gone_card(docs, current)}{expiry_chip(docs, current)} }
        });
        let card = container
            .query_selector(".ambre-gone-card")
            .unwrap()
            .unwrap();
        let text = card.text_content().unwrap();
        assert!(text.starts_with("This document was deleted"), "{text}");
        assert!(text.contains("Budget expired on "), "{text}");

        docs.update(|list| list.retain(|d| d.document_id != gone));
        leptos::task::tick().await;
        let text = container
            .query_selector(".ambre-gone-card")
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap();
        assert!(text.starts_with("This document cannot be opened"), "{text}");
        assert!(
            text.contains("or it expired: this instance deletes a document 30 days"),
            "{text}"
        );

        current.set(Some(open));
        leptos::task::tick().await;
        assert!(
            container
                .query_selector(".ambre-gone-card")
                .unwrap()
                .is_none()
        );
        let chip = container
            .query_selector(".ambre-expiry.ambre-expiry-soon")
            .unwrap()
            .unwrap();
        assert_eq!(chip.text_content().unwrap(), "Deleted in 3 days");
        assert_eq!(
            container
                .query_selector(".ambre-expiry-lead")
                .unwrap()
                .unwrap()
                .text_content()
                .unwrap(),
            "Deleted in "
        );

        limits.set(ambre_bus::InstanceLimits::default());
        leptos::task::tick().await;
        assert!(container.query_selector(".ambre-expiry").unwrap().is_none());
        container.remove();
    }

    /// A palette that lists the rows of the shell, mounted open, the sink of
    /// those rows, and what each row reaches (`CHROME-465` to `CHROME-469`).
    struct ShellPalette {
        container: web_sys::Element,
        theme_sig: RwSignal<ambre_canvas::Theme>,
        settings_open: RwSignal<ambre_chrome::Openness>,
        homes: RwSignal<usize>,
        fold: RwSignal<ambre_chrome::Fold>,
        from_shell: ambre_bus::conduit::Receiver<LogicCommand>,
        /// The mount: its drop unmounts the panel and removes its window
        /// listeners, so no later test reaches them.
        _mounted: Box<dyn std::any::Any>,
    }

    impl ShellPalette {
        /// Mounts the palette of a Prose page beside a collapsed context panel.
        fn mount() -> Self {
            use wasm_bindgen::JsCast as _;
            let page = web_sys::window()
                .and_then(|w| w.document())
                .expect("a page");
            let container = page.create_element("div").expect("a container");
            page.body()
                .expect("a body")
                .append_child(&container)
                .expect("appended");
            let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
            let theme_sig = RwSignal::new(ambre_canvas::Theme::Light);
            let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);
            let homes = RwSignal::new(0_usize);
            let prefs = ambre_chrome::PanelPrefs::new(
                ambre_chrome::DockSide::Right,
                ambre_chrome::PanelWidth::DEFAULT,
                ambre_chrome::Fold::Rail,
            );
            let fold = prefs.fold;
            let (to_logic, from_shell) =
                ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                    ambre_bus::conduit::ChannelSlots,
                >::of::<8>());
            let to_logic = crate::outbox::ShellOutbox::new(to_logic);
            let mounted = leptos::mount::mount_to(target, move || {
                let on_shell = shell_row_sink(ShellReach {
                    theme_ctl: ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light),
                    theme_sig,
                    to_logic: to_logic.clone(),
                    toasts: Toasts::new(),
                    settings_open,
                    home: Callback::new(move |()| homes.update(|n| *n += 1)),
                });
                view! {
                    <ambre_chrome::ContextPanel
                        prefs=prefs
                        title="Nothing selected"
                        sections=Signal::stored(Vec::<ambre_chrome::PanelSection>::new())
                        cover=RwSignal::new(ambre_client_core::cover::Cover::default())
                    />
                    <ambre_chrome::CommandPalette
                        open=RwSignal::new(ambre_chrome::Openness::Open)
                        table=palette_table(DocType::Prose)
                        icon=palette_icon(DocType::Prose)
                        on_command=Callback::new(|_| {})
                        shell=palette_shell(DocType::Prose)
                        on_shell=on_shell
                    />
                }
            });
            Self {
                container,
                theme_sig,
                settings_open,
                homes,
                fold,
                from_shell,
                _mounted: Box::new(mounted),
            }
        }

        /// Clicks the row of the palette that reads `label`.
        async fn choose(&self, label: &str) {
            use wasm_bindgen::JsCast as _;
            let rows = self
                .container
                .query_selector_all(".ambre-palette-row")
                .expect("a selector");
            let row = (0..rows.length())
                .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
                .find(|row| {
                    row.query_selector(".ambre-palette-label")
                        .ok()
                        .flatten()
                        .and_then(|l| l.text_content())
                        .as_deref()
                        == Some(label)
                })
                .unwrap_or_else(|| panic!("a row reads {label}"));
            row.click();
            leptos::task::tick().await;
        }

        /// The commands the shell sent to the Logic thread since the last read.
        fn sent(&self) -> Vec<LogicCommand> {
            std::iter::from_fn(|| self.from_shell.try_recv().ok()).collect()
        }
    }

    impl Drop for ShellPalette {
        fn drop(&mut self) {
            self.container.remove();
        }
    }

    /// The palette row Show the panel opens a collapsed context panel
    /// (`CHROME-465`).
    #[wasm_bindgen_test]
    async fn the_show_the_panel_row_opens_a_collapsed_panel() {
        let palette = ShellPalette::mount();
        leptos::task::tick().await;
        assert_eq!(palette.fold.get_untracked(), ambre_chrome::Fold::Rail);
        palette.choose("Show the panel").await;
        assert_eq!(palette.fold.get_untracked(), ambre_chrome::Fold::Open);
    }

    /// The palette row Back to home runs the path to the home that All
    /// documents runs (`CHROME-466`).
    #[wasm_bindgen_test]
    async fn the_back_to_home_row_opens_the_home() {
        let palette = ShellPalette::mount();
        leptos::task::tick().await;
        palette.choose("Back to home").await;
        assert_eq!(palette.homes.get_untracked(), 1);
        assert!(palette.sent().is_empty(), "the home sends nothing");
    }

    /// The palette row Dark theme switches the theme and writes it to the
    /// account, as Theme of the avatar menu does (`CHROME-467`).
    #[wasm_bindgen_test]
    async fn the_dark_theme_row_switches_the_theme() {
        let palette = ShellPalette::mount();
        leptos::task::tick().await;
        palette.choose("Dark theme").await;
        assert_eq!(palette.theme_sig.get_untracked(), ambre_canvas::Theme::Dark);
        let changes = palette
            .sent()
            .into_iter()
            .filter(|cmd| matches!(cmd, LogicCommand::ChangeSetting { .. }))
            .count();
        assert_eq!(changes, 1);
        crate::platform::apply_theme_attr(ambre_canvas::Theme::Light);
    }

    /// The palette row Settings opens the settings dialog (`CHROME-468`).
    #[wasm_bindgen_test]
    async fn the_settings_row_opens_the_settings_dialog() {
        let palette = ShellPalette::mount();
        leptos::task::tick().await;
        palette.choose("Settings").await;
        assert_eq!(
            palette.settings_open.get_untracked(),
            ambre_chrome::Openness::Open
        );
    }

    /// The palette row Sign out asks the threads to end the session once
    /// (`CHROME-469`).
    #[wasm_bindgen_test]
    async fn the_sign_out_row_ends_the_session_once() {
        let palette = ShellPalette::mount();
        leptos::task::tick().await;
        palette.choose("Sign out").await;
        let logouts = palette
            .sent()
            .into_iter()
            .filter(|cmd| {
                matches!(
                    cmd,
                    LogicCommand::Rest {
                        cmd: RestCommand::Logout,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(logouts, 1);
    }

    /// Prose, Trame and Toile list the rows of the shell after their table,
    /// and Murmure keeps the palette of its own mockup (`CHROME-008`).
    #[wasm_bindgen_test]
    fn the_palette_lists_the_shell_rows_on_the_three_pages() {
        for kind in [DocType::Prose, DocType::Trame, DocType::Toile] {
            assert_eq!(palette_shell(kind), ambre_chrome::ShellRow::ALL, "{kind:?}");
        }
        assert!(palette_shell(DocType::Murmure).is_empty());
    }

    /// The palette is fed each application's whole table, not a menu's subset
    /// (`CHROME-008`). A Toile menu lists fewer ids than the board declares.
    #[wasm_bindgen_test]
    fn the_palette_is_fed_the_whole_declared_table() {
        let ids = |table: &[ambre_chrome::commands::Command]| {
            table.iter().map(|c| c.id).collect::<Vec<_>>()
        };
        let fed = |kind| ids(palette_table(kind));
        assert_eq!(
            fed(DocType::Toile),
            ids(ambre_toile::ui::commands::COMMANDS)
        );
        assert_eq!(fed(DocType::Prose), ids(ambre_prose::commands::COMMANDS));
        assert_eq!(fed(DocType::Trame), ids(trame_chrome::COMMANDS));
        assert_eq!(
            fed(DocType::Murmure),
            ids(ambre_murmure::ui::commands::COMMANDS)
        );
        assert!(fed(DocType::Toile).len() > ambre_toile::ui::menu::COMMANDS.len());
        // The header finds the palette command of each table by its chord.
        let palette = |kind| palette_command(kind).map(|c| c.id);
        assert_eq!(
            palette(DocType::Toile),
            Some(ambre_toile::ui::commands::PALETTE)
        );
        assert_eq!(
            palette(DocType::Prose),
            Some(ambre_prose::commands::PALETTE)
        );
        assert_eq!(palette(DocType::Trame), Some(trame_chrome::PALETTE));
        assert_eq!(
            palette(DocType::Murmure),
            Some(ambre_murmure::ui::commands::PALETTE)
        );
    }

    /// `CHROME-307`: the Ambre menu of a board lists Start
    /// presentation after Rename, under a rule, with its icon and its chord
    /// `F5`. A press on it runs the start of the presentation.
    #[wasm_bindgen_test]
    async fn the_board_menu_starts_the_presentation_after_rename() {
        use wasm_bindgen::JsCast as _;
        let ran = RwSignal::new(None::<StaticKey<Commands>>);
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a document");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let _mounted = mount_owned(target, move || {
            view! {
                <leptos_router::components::Router>
                    <HeaderTitle
                        docs=RwSignal::new(Vec::new())
                        current_doc=RwSignal::new(None)
                        palette=palette_command(DocType::Toile)
                        table=ambre_toile::ui::commands::COMMANDS
                        on_command=Callback::new(move |id| ran.set(Some(id)))
                        about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                        file_menu=file_menu(DocType::Toile)
                        booted=DocType::Toile
                    />
                </leptos_router::components::Router>
            }
        });
        let click = |selector: &str| {
            container
                .query_selector(selector)
                .expect("a selector")
                .unwrap_or_else(|| panic!("{selector}"))
                .dyn_ref::<web_sys::HtmlElement>()
                .expect("an element")
                .click();
        };
        click(".ambre-brand .ambre-header-menu-button");
        leptos::task::tick().await;
        let list = container
            .query_selector(".ambre-brand .ambre-header-menu-list")
            .expect("a selector")
            .expect("the menu opens");
        let parts = list.children();
        let classes: Vec<String> = (0..parts.length())
            .filter_map(|i| parts.item(i))
            .map(|e| e.class_name())
            .collect();
        let rename = classes
            .iter()
            .position(|c| c.contains("ambre-menu-rename"))
            .expect("Rename");
        assert!(
            classes[rename + 1].contains("ambre-menu-sep"),
            "{classes:?}"
        );
        assert!(
            classes[rename + 2].contains("ambre-menu-view"),
            "{classes:?}"
        );
        let start = list
            .query_selector(".ambre-menu-view")
            .expect("a selector")
            .expect("the start of the presentation");
        let text = start.text_content().unwrap_or_default();
        assert!(text.contains("Start presentation"), "{text}");
        assert!(text.contains("F5"), "{text}");
        assert_eq!(
            start.get_attribute("aria-keyshortcuts").as_deref(),
            Some("F5")
        );
        assert!(
            start.query_selector("svg").ok().flatten().is_some(),
            "an icon"
        );
        click(".ambre-menu-view");
        leptos::task::tick().await;
        assert_eq!(
            ran.get_untracked(),
            Some(ambre_toile::ui::menu_bar::PRESENT)
        );
        container.remove();
    }

    /// The header names the open document (`CHROME-203`). The Ambre menu
    /// lists the entries of the mockup in order, each with its icon
    /// (`CHROME-296`), the way home first (`CHROME-155`), and no other
    /// (`CHROME-307`).
    ///
    /// Import... runs the one picker (`CHROME-298`). Export
    /// opens its rows in place (`CHROME-300`). An entry still to build runs
    /// nothing (`CHROME-305`). Help opens the about dialog (`CHROME-306`).
    ///
    /// The way home moves the address bar home (`CHROME-204`) with no reload
    /// (`CHROME-205`). A page with no document shows the menu alone.
    #[wasm_bindgen_test]
    async fn the_header_links_home_and_names_the_open_document() {
        use wasm_bindgen::JsCast as _;
        let document_id = Id::<Document>::mint();
        let docs = RwSignal::new(vec![crate::landing::DocItem {
            document_id,
            doc_type: DocType::Prose,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
            updated_at: None,
            member_count: ambre_core::Count::<ambre_core::Members>::ONE,
            role: ambre_bus::Role::Owner,
            owner: None,
            expires_at: None,
        }]);
        let current_doc = RwSignal::new(None);
        let ran = RwSignal::new(None::<StaticKey<Commands>>);
        let about_open = RwSignal::new(ambre_chrome::Openness::Closed);
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a document");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let _mounted = mount_owned(target, move || {
            view! {
                <leptos_router::components::Router>
                    <HeaderTitle
                        docs=docs
                        current_doc=current_doc
                        palette=palette_command(DocType::Prose)
                        table=ambre_prose::commands::COMMANDS
                        on_command=Callback::new(move |id| ran.set(Some(id)))
                        about_open=about_open
                        file_menu=file_menu(DocType::Prose)
                    />
                </leptos_router::components::Router>
            }
        });
        let query = |selector: &str| container.query_selector(selector).expect("a selector");
        let click = |selector: &str| {
            query(selector)
                .unwrap_or_else(|| panic!("{selector}"))
                .dyn_ref::<web_sys::HtmlElement>()
                .expect("an element")
                .click();
        };
        let brand = ".ambre-brand .ambre-header-menu-button";
        assert!(
            query("a.ambre-menu-home").is_none(),
            "the menu starts closed"
        );
        assert!(query(".ambre-doc-name").is_none(), "no document, no name");

        // The entries of the mockup, in order, each with its icon.
        click(brand);
        leptos::task::tick().await;
        let items = container
            .query_selector_all(".ambre-brand [role=\"menuitem\"]")
            .expect("the items");
        let entries: Vec<web_sys::Element> = (0..items.length())
            .filter_map(|i| items.item(i)?.dyn_into::<web_sys::Element>().ok())
            .collect();
        let kinds: Vec<String> = entries
            .iter()
            .map(|e| {
                e.class_name()
                    .split_whitespace()
                    .find(|w| *w != "ambre-menu-item")
                    .unwrap_or("")
                    .to_owned()
            })
            .collect();
        assert_eq!(
            kinds,
            [
                "ambre-menu-home",
                "ambre-menu-new",
                "ambre-menu-import",
                "ambre-menu-export",
                // Page setup... sits between Export and Print in Prose.
                "ambre-menu-setup",
                "ambre-menu-print",
                "ambre-menu-history",
                "ambre-menu-rename",
                "ambre-menu-search",
                "ambre-menu-shortcuts",
                "ambre-menu-help",
            ]
        );
        let names: Vec<String> = entries
            .iter()
            .map(|e| e.text_content().unwrap_or_default().trim().to_owned())
            .collect();
        assert_eq!(names[0], "Ambre home");
        assert!(names[2].starts_with("Import..."), "{}", names[2]);
        assert_eq!(names[4], "Page setup...");
        assert!(names[5].starts_with("Print"), "{}", names[5]);
        assert!(names[9].starts_with("Keyboard shortcuts"), "{}", names[9]);
        assert!(
            entries
                .iter()
                .all(|e| e.query_selector("svg").ok().flatten().is_some()),
            "an icon per entry"
        );
        // Version history alone is still to build (`CHROME-305`,
        // `CHROME-379`).
        for (k, entry) in entries.iter().enumerate() {
            assert_eq!(
                entry.get_attribute("aria-disabled").as_deref() == Some("true"),
                k == 6,
                "{}",
                kinds[k]
            );
        }

        // An entry still to build runs nothing.
        click(".ambre-menu-history");
        leptos::task::tick().await;
        assert_eq!(ran.get_untracked(), None);

        // Import... runs the one picker of the application.
        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-import");
        leptos::task::tick().await;
        assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::IMPORT));

        // Export opens its rows in place: the menu stays open, and each row
        // names its format and its extension.
        click(brand);
        leptos::task::tick().await;
        assert!(
            query(".ambre-export-menu").is_none(),
            "the submenu starts closed"
        );
        click(".ambre-menu-export");
        leptos::task::tick().await;
        assert!(query("a.ambre-menu-home").is_some(), "the menu stays open");
        let rows = container
            .query_selector_all(".ambre-export-menu .ambre-export-row")
            .expect("the rows");
        let labels: Vec<String> = (0..rows.length())
            .filter_map(|i| rows.item(i)?.text_content())
            .map(|t| t.trim().to_owned())
            .collect();
        assert_eq!(labels.len(), ambre_prose::commands::FILE_MENU.exports.len());
        assert_eq!(
            labels[..3],
            ["PDF (.pdf)...", "Microsoft Word (.docx)", "Markdown (.md)"]
        );
        // A separator follows the three rows of the mockup (`CHROME-386`).
        let third: web_sys::Element = rows
            .item(2)
            .and_then(|n| n.dyn_into().ok())
            .expect("a third row");
        assert!(
            third
                .next_element_sibling()
                .is_some_and(|e| e.class_name().contains("ambre-export-sep")),
            "the separator follows the third row"
        );
        assert_eq!(
            container
                .query_selector_all(".ambre-export-menu .ambre-export-sep")
                .expect("the separators")
                .length(),
            1
        );
        click(".ambre-export-menu .ambre-export-row");
        leptos::task::tick().await;
        assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::EXPORT_PDF));
        assert!(
            query("a.ambre-menu-home").is_none(),
            "a row closes the menu"
        );

        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-search");
        leptos::task::tick().await;
        assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::PALETTE));
        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-help");
        leptos::task::tick().await;
        assert_eq!(about_open.get_untracked(), ambre_chrome::Openness::Open);

        click(brand);
        leptos::task::tick().await;
        let home = query("a.ambre-menu-home").expect("the way home");
        assert_eq!(home.get_attribute("href").as_deref(), Some("/"));

        current_doc.set(Some(document_id));
        leptos::task::tick().await;
        let name = query(".ambre-doc-name").expect("the name of the open document");
        let name: &web_sys::HtmlInputElement = name.dyn_ref().expect("a field");
        assert_eq!(name.value(), "Plan");

        // A plain click moves the address bar home, which the frame loop reads.
        let window = web_sys::window().expect("a window");
        let history = window.history().expect("a history");
        let runner = window.location().href().expect("the runner address");
        let doc = crate::route::doc_path(DocType::Prose, document_id);
        history
            .push_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&doc))
            .expect("a document address");
        let button = query(brand).expect("the Ambre menu button");
        home.dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        let path = window.location().pathname().expect("a path");
        history
            .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
            .expect("the runner address back");
        assert_eq!(path, "/", "the address bar goes home");
        assert!(
            button.is_connected(),
            "the page did not reload (`CHROME-205`)"
        );
        container.remove();
    }

    /// `Ctrl+P`, `F2` and `Ctrl+/` run Print, Rename and Keyboard shortcuts
    /// while the Ambre menu is closed, as the entries do (`CHROME-372`). A
    /// key the content consumed first stays the content's (`CHROME-461`).
    #[wasm_bindgen_test]
    async fn the_chords_of_the_ambre_menu_run_their_entries() {
        use wasm_bindgen::JsCast as _;
        let document_id = Id::<Document>::mint();
        let docs = RwSignal::new(vec![crate::landing::DocItem {
            document_id,
            doc_type: DocType::Prose,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
            updated_at: None,
            member_count: ambre_core::Count::<ambre_core::Members>::ONE,
            role: ambre_bus::Role::Owner,
            owner: None,
            expires_at: None,
        }]);
        let current_doc = RwSignal::new(Some(document_id));
        let ran = RwSignal::new(None::<StaticKey<Commands>>);
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a document");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let (to_logic, _from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let outbox = crate::outbox::ShellOutbox::new(to_logic);
        let _mounted = mount_owned(target, move || {
            provide_context(crate::creating::Creator {
                to_logic: outbox,
                toasts: ambre_chrome::Toasts::new(),
            });
            view! {
                <leptos_router::components::Router>
                    <HeaderTitle
                        docs=docs
                        current_doc=current_doc
                        palette=palette_command(DocType::Prose)
                        table=ambre_prose::commands::COMMANDS
                        on_command=Callback::new(move |id| ran.set(Some(id)))
                        about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                        on_rename=Some(Callback::new(|_| {}))
                        file_menu=file_menu(DocType::Prose)
                        booted=DocType::Prose
                    />
                </leptos_router::components::Router>
            }
        });
        leptos::task::tick().await;
        let query = |selector: &str| container.query_selector(selector).expect("a selector");
        // A key on `on`, which bubbles to the window. Answers whether a
        // listener took the key from the browser.
        let press = |on: &web_sys::EventTarget, key: &str, code: &str, ctrl: bool| {
            let init = web_sys::KeyboardEventInit::new();
            init.set_key(key);
            init.set_code(code);
            init.set_ctrl_key(ctrl);
            init.set_bubbles(true);
            init.set_cancelable(true);
            let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
                .expect("a key event");
            on.dispatch_event(&ev).expect("dispatched");
            ev.default_prevented()
        };
        let body: web_sys::EventTarget = page.body().expect("a body").into();
        assert!(
            query("a.ambre-menu-home").is_none(),
            "the menu stays closed"
        );

        // The default of another chord is not read: listeners other tests
        // leave on the document may take it.
        press(&body, "j", "KeyJ", true);
        assert_eq!(ran.get_untracked(), None, "another chord runs nothing");

        // Ctrl+P runs the PDF row of Export, and the browser prints nothing.
        assert!(press(&body, "p", "KeyP", true), "the chord is the page's");
        assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::EXPORT_PDF));

        // F2 puts the keys in the name, all of it selected.
        assert!(press(&body, "F2", "F2", false));
        leptos::task::tick().await;
        let name: web_sys::HtmlInputElement = query(".ambre-doc-name")
            .expect("the name")
            .dyn_into()
            .expect("a field");
        assert!(
            page.active_element().is_some_and(|e| e == *name.as_ref()),
            "the name holds the keys"
        );
        assert_eq!(name.selection_start().ok().flatten(), Some(0));
        assert_eq!(name.selection_end().ok().flatten(), Some(4));
        let _ = name.blur();

        // Ctrl+/ opens the list of the shortcuts.
        assert!(press(&body, "/", "Slash", true));
        leptos::task::tick().await;
        let dialog: web_sys::HtmlDialogElement = query("dialog.ambre-shortcuts")
            .expect("the list")
            .dyn_into()
            .expect("a dialog");
        assert!(dialog.open(), "the list opens");
        dialog.close();
        leptos::task::tick().await;

        // A key the content consumed on its way up stays the content's: the
        // name keeps no focus.
        let content = page.create_element("div").expect("a content");
        container.append_child(&content).expect("appended");
        let consume = wasm_bindgen::closure::Closure::<dyn FnMut(web_sys::Event)>::new(
            |ev: web_sys::Event| ev.prevent_default(),
        );
        content
            .add_event_listener_with_callback("keydown", consume.as_ref().unchecked_ref())
            .expect("a listener");
        let content: web_sys::EventTarget = content.into();
        press(&content, "F2", "F2", false);
        leptos::task::tick().await;
        assert!(
            !page.active_element().is_some_and(|e| e == *name.as_ref()),
            "a consumed F2 renames nothing"
        );
        ran.set(None);
        press(&content, "p", "KeyP", true);
        assert_eq!(
            ran.get_untracked(),
            None,
            "a consumed Ctrl+P prints nothing"
        );
        drop(consume);
        container.remove();
    }

    /// New document, Print, Rename and Keyboard shortcuts each run their
    /// command from the Ambre menu (`CHROME-308`). New document opens one
    /// row per kind the launcher creates, and a row opens a new document of
    /// that kind (`CHROME-368`). Print runs the paged export
    /// (`CHROME-369`). Rename puts the keys in the name, its text selected
    /// (`CHROME-370`). Keyboard shortcuts lists each chorded command of the
    /// table with its chords (`CHROME-371`).
    #[wasm_bindgen_test]
    async fn the_file_entries_of_the_ambre_menu_reach_their_commands() {
        use wasm_bindgen::JsCast as _;
        let document_id = Id::<Document>::mint();
        let docs = RwSignal::new(vec![crate::landing::DocItem {
            document_id,
            doc_type: DocType::Prose,
            name: Some(ambre_core::Validated::<ambre_core::Name>::parse("Plan").expect("a name")),
            updated_at: None,
            member_count: ambre_core::Count::<ambre_core::Members>::ONE,
            role: ambre_bus::Role::Owner,
            owner: None,
            expires_at: None,
        }]);
        let current_doc = RwSignal::new(Some(document_id));
        let ran = RwSignal::new(None::<StaticKey<Commands>>);
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a document");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        // The queue to the Logic thread, whose far end the test reads: a row
        // of New document asks it for the create (`BUS-047`).
        let (to_logic, from_ui) = ambre_bus::conduit::local(ambre_core::Bounded::<
            ambre_bus::conduit::ChannelSlots,
        >::of::<8>());
        let outbox = crate::outbox::ShellOutbox::new(to_logic);
        let _mounted = mount_owned(target, move || {
            provide_context(crate::creating::Creator {
                to_logic: outbox,
                toasts: ambre_chrome::Toasts::new(),
            });
            view! {
                <leptos_router::components::Router>
                    <HeaderTitle
                        docs=docs
                        current_doc=current_doc
                        palette=palette_command(DocType::Prose)
                        table=ambre_prose::commands::COMMANDS
                        on_command=Callback::new(move |id| ran.set(Some(id)))
                        about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                        on_rename=Some(Callback::new(|_| {}))
                        file_menu=file_menu(DocType::Prose)
                        booted=DocType::Prose
                    />
                </leptos_router::components::Router>
            }
        });
        let query = |selector: &str| container.query_selector(selector).expect("a selector");
        let click = |selector: &str| {
            query(selector)
                .unwrap_or_else(|| panic!("{selector}"))
                .dyn_ref::<web_sys::HtmlElement>()
                .expect("an element")
                .click();
        };
        let brand = ".ambre-brand .ambre-header-menu-button";

        // Print runs the PDF row of Export.
        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-print");
        leptos::task::tick().await;
        assert_eq!(ran.get_untracked(), Some(ambre_prose::commands::EXPORT_PDF));
        assert!(
            query("a.ambre-menu-home").is_none(),
            "Print closes the menu"
        );

        // Rename puts the keys in the name of the document, all of it
        // selected.
        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-rename");
        leptos::task::tick().await;
        let name: web_sys::HtmlInputElement = query(".ambre-doc-name")
            .expect("the name")
            .dyn_into()
            .expect("a field");
        assert!(
            page.active_element().is_some_and(|e| e == *name.as_ref()),
            "the name holds the keys"
        );
        assert_eq!(name.selection_start().ok().flatten(), Some(0));
        assert_eq!(name.selection_end().ok().flatten(), Some(4));
        let _ = name.blur();

        // Keyboard shortcuts opens the list: one row per chorded command,
        // each naming its command and showing its chords.
        click(brand);
        leptos::task::tick().await;
        click(".ambre-menu-shortcuts");
        leptos::task::tick().await;
        let dialog: web_sys::HtmlDialogElement = query("dialog.ambre-shortcuts")
            .expect("the list")
            .dyn_into()
            .expect("a dialog");
        assert!(dialog.open(), "the list opens");
        let chorded: Vec<&ambre_chrome::commands::Command> = ambre_prose::commands::COMMANDS
            .iter()
            .filter(|c| !c.keybindings.is_empty())
            .collect();
        let rows = dialog
            .query_selector_all(".ambre-shortcuts-table tr")
            .expect("the rows");
        assert_eq!(rows.length() as usize, chorded.len());
        let first = rows.item(0).expect("a row");
        let first_text = first.text_content().unwrap_or_default();
        assert!(first_text.contains(chorded[0].title.en), "{first_text}");
        let keys = dialog
            .query_selector_all(".ambre-shortcuts-table tr:first-child kbd")
            .expect("the chords");
        assert_eq!(keys.length() as usize, chorded[0].keybindings.len());
        dialog.close();
        leptos::task::tick().await;

        // New document opens one row per kind, in the order of the launcher.
        click(brand);
        leptos::task::tick().await;
        assert!(
            query(".ambre-new-menu").is_none(),
            "the submenu starts closed"
        );
        click(".ambre-menu-new");
        leptos::task::tick().await;
        assert!(query("a.ambre-menu-home").is_some(), "the menu stays open");
        let rows = container
            .query_selector_all(".ambre-new-menu .ambre-new-row")
            .expect("the rows");
        let kinds: Vec<String> = (0..rows.length())
            .filter_map(|i| rows.item(i)?.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.get_attribute("data-kind"))
            .collect();
        let creatable: Vec<String> = DocType::creatable()
            .iter()
            .map(|k| k.name().to_owned())
            .collect();
        assert_eq!(kinds, creatable);
        // Export closes it: one submenu at a time.
        click(".ambre-menu-export");
        leptos::task::tick().await;
        assert!(query(".ambre-new-menu").is_none(), "one submenu at a time");
        assert!(query(".ambre-export-menu").is_some());
        click(".ambre-menu-new");
        leptos::task::tick().await;
        assert!(query(".ambre-export-menu").is_none());

        // A row asks the Logic thread for a document of its kind and opens
        // nothing yet (`BUS-047`).
        let window = web_sys::window().expect("a window");
        let history = window.history().expect("a history");
        let runner = window.location().href().expect("the runner address");
        let runner_path = window.location().pathname().expect("a path");
        click(".ambre-new-row[data-kind=\"Prose\"]");
        leptos::task::tick().await;
        assert!(
            matches!(
                from_ui.try_recv(),
                Ok(ambre_logic::app::LogicCommand::CreateDocument {
                    doc_type: DocType::Prose
                })
            ),
            "the row asks for a Prose document"
        );
        assert_eq!(
            window.location().pathname().expect("a path"),
            runner_path,
            "nothing opens before the store holds the document"
        );

        // Once the store holds its first state, the switchboard opens the
        // new document in place, at its address: the booted kind.
        struct Nobody;
        impl crate::switchboard::Roster for Nobody {
            fn member_name(
                &self,
                _: Id<ambre_core::id::User>,
            ) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
                None
            }
            fn take_invite(
                &self,
                _: Id<ambre_core::id::User>,
            ) -> Option<Id<ambre_core::id::Channel>> {
                None
            }
        }
        let created = Id::<Document>::mint();
        let stored = ambre_logic::app::UiEvent::Created {
            document_id: created,
            doc_type: DocType::Prose,
        };
        let shown = crate::switchboard::Shown {
            current: Some(document_id),
            status: crate::ChromeStatus::default(),
            keys: None,
            account_form: crate::switchboard::AccountForm::Hidden,
        };
        let mut switchboard =
            crate::switchboard::Switchboard::new(crate::switchboard::Page::Document);
        for effect in switchboard.service(&stored, shown, &Nobody) {
            if let crate::switchboard::Effect::OpenCreated {
                doc_type,
                document_id,
            } = effect
            {
                crate::creating::created(doc_type, document_id);
            }
        }
        leptos::task::tick().await;
        let path = window.location().pathname().expect("a path");
        history
            .replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some(&runner))
            .expect("the runner address back");
        assert_eq!(path, crate::route::doc_path(DocType::Prose, created));
        assert!(
            query("a.ambre-menu-home").is_none(),
            "a row closes the menu"
        );
        container.remove();
    }

    /// The header lays out the Ambre menu, the name, the sync state and the
    /// search field, then Share and the avatar menu alone (`CHROME-243`).
    /// Share is the primary button and opens the share dialog
    /// (`CHROME-244`). The theme sits in the avatar menu, the about dialog
    /// in the Ambre menu, and no icon button of the header holds either.
    /// The mark and the avatar alone open a menu (`CHROME-161`), and the
    /// avatar menu runs the pointer of the board (`CHROME-156`).
    #[wasm_bindgen_test]
    async fn the_header_ends_on_share_and_the_avatar_menu() {
        use wasm_bindgen::JsCast as _;
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let container = page.create_element("div").expect("a container");
        page.body()
            .expect("a body")
            .append_child(&container)
            .expect("appended");
        let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
        let theme_sig = RwSignal::new(ambre_canvas::Theme::Light);
        let share_open = RwSignal::new(ambre_chrome::Openness::Closed);
        let current_doc = RwSignal::new(Some(Id::<Document>::mint()));
        let (to_logic, from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<8>());
        let to_logic = crate::outbox::ShellOutbox::new(to_logic);
        let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);
        let _mounted = mount_owned(target, move || {
            view! {
                <leptos_router::components::Router>
                    <header class="ambre-header">
                        <ShellHeader
                            theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                            to_logic=to_logic.clone()
                            theme_sig=theme_sig
                            toasts=Toasts::new()
                            chrome_status=RwSignal::new(ChromeStatus::default())
                            current_doc=current_doc
                            share_open=share_open
                            about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            settings_open=settings_open
                            username=RwSignal::new(None)
                            me=RwSignal::new(None)
                            peers=RwSignal::new(None)
                            members=RwSignal::new(Vec::new())
                            docs=RwSignal::new(Vec::new())
                            palette=palette_command(DocType::Toile)
                            table=ambre_toile::ui::commands::COMMANDS
                            on_command=Callback::new(|_| {})
                        />
                    </header>
                </leptos_router::components::Router>
            }
        });
        leptos::task::tick().await;
        let header = container
            .query_selector(".ambre-header")
            .expect("a selector")
            .expect("the header");
        let classes: Vec<String> = (0..header.children().length())
            .filter_map(|i| header.children().item(i))
            .map(|el| el.class_name())
            .collect();
        let order: Vec<&str> = classes
            .iter()
            .map(|c| {
                c.split_whitespace()
                    .find(|w| w.starts_with("ambre-"))
                    .unwrap_or("")
            })
            .collect();
        assert_eq!(
            order,
            [
                "ambre-header-menu",
                "ambre-doc-name",
                "ambre-sync",
                "ambre-command-search",
                "ambre-header-end"
            ],
            "{classes:?}"
        );
        let end = container
            .query_selector(".ambre-header-end")
            .expect("a selector")
            .expect("the end");
        let ends: Vec<String> = (0..end.children().length())
            .filter_map(|i| end.children().item(i))
            .map(|el| el.class_name())
            .collect();
        assert_eq!(ends.len(), 2, "{ends:?}");
        assert!(ends[0].contains("ambre-primary-button"), "{ends:?}");
        assert!(ends[1].contains("ambre-account-menu"), "{ends:?}");
        assert!(
            container
                .query_selector("button.icon")
                .expect("a selector")
                .is_none(),
            "no icon button of its own"
        );
        // Only the mark and the avatar open a menu, each with a subject. No
        // bar of menus shows, and no button opens a list of commands alone
        // (`CHROME-160`, `CHROME-161`). No icon of the header goes untipped
        // (`CHROME-185`).
        let openers = container
            .query_selector_all("[aria-haspopup=\"menu\"]")
            .expect("a selector");
        let menus: Vec<String> = (0..openers.length())
            .filter_map(|i| openers.item(i)?.dyn_into::<web_sys::Element>().ok())
            .filter_map(|e| e.closest(".ambre-header-menu").ok().flatten())
            .map(|e| e.class_name())
            .collect();
        assert_eq!(openers.length(), 2, "{menus:?}");
        assert!(menus[0].contains("ambre-brand"), "{menus:?}");
        assert!(menus[1].contains("ambre-account-menu"), "{menus:?}");
        assert!(
            container
                .query_selector("[role=\"menubar\"]")
                .expect("a selector")
                .is_none()
        );
        assert_eq!(
            ambre_chrome::untipped_icons(&header, ambre_toile::ui::commands::COMMANDS),
            Vec::<String>::new()
        );

        let press = |selector: &str| {
            container
                .query_selector(selector)
                .expect("a selector")
                .unwrap_or_else(|| panic!("{selector}"))
                .dyn_ref::<web_sys::HtmlElement>()
                .expect("an element")
                .click();
        };
        press(".ambre-primary-button");
        leptos::task::tick().await;
        assert_eq!(share_open.get_untracked(), ambre_chrome::Openness::Open);

        // The avatar menu lists the name, Settings, the theme with its
        // value, and Sign out, in that order (`CHROME-309`).
        press(".ambre-account-menu .ambre-header-menu-button");
        leptos::task::tick().await;
        let items = container
            .query_selector_all(".ambre-account-menu [role=\"menuitem\"]")
            .expect("a selector");
        let kinds: Vec<String> = (0..items.length())
            .filter_map(|i| items.item(i)?.dyn_into::<web_sys::Element>().ok())
            .map(|e| e.class_name())
            .collect();
        assert_eq!(kinds.len(), 3, "{kinds:?}");
        assert!(kinds[0].contains("ambre-menu-settings"), "{kinds:?}");
        assert!(kinds[1].contains("ambre-menu-theme"), "{kinds:?}");
        assert!(kinds[2].contains("ambre-menu-sign-out"), "{kinds:?}");
        assert!(
            container
                .query_selector(".ambre-account-menu .ambre-menu-who + hr + .ambre-menu-settings")
                .expect("a selector")
                .is_some(),
            "the name comes first"
        );
        let value = || {
            container
                .query_selector(".ambre-menu-theme .ambre-menu-value")
                .expect("a selector")
                .and_then(|v| v.text_content())
        };
        assert_eq!(value().as_deref(), Some("light"));

        // The theme switches, and the entry names the theme it holds
        // (`CHROME-311`).
        press(".ambre-menu-theme");
        leptos::task::tick().await;
        assert_eq!(theme_sig.get_untracked(), ambre_canvas::Theme::Dark);
        assert!(
            container
                .query_selector(".ambre-menu-theme")
                .expect("a selector")
                .is_none(),
            "a pick closes the avatar menu"
        );
        press(".ambre-account-menu .ambre-header-menu-button");
        leptos::task::tick().await;
        assert_eq!(value().as_deref(), Some("dark"));

        // Settings opens the settings dialog (`CHROME-313`).
        press(".ambre-menu-settings");
        leptos::task::tick().await;
        assert_eq!(settings_open.get_untracked(), ambre_chrome::Openness::Open);

        // Sign out asks the threads to end the session (`CHROME-312`).
        while from_shell.try_recv().is_ok() {}
        press(".ambre-account-menu .ambre-header-menu-button");
        leptos::task::tick().await;
        press(".ambre-menu-sign-out");
        leptos::task::tick().await;
        let logouts = std::iter::from_fn(|| from_shell.try_recv().ok())
            .filter(|cmd| {
                matches!(
                    cmd,
                    LogicCommand::Rest {
                        cmd: RestCommand::Logout,
                        ..
                    }
                )
            })
            .count();
        assert_eq!(logouts, 1);
        current_doc.set(None);
        leptos::task::tick().await;
        assert!(
            container
                .query_selector(".ambre-primary-button")
                .expect("a selector")
                .is_none(),
            "no document, nothing to share"
        );
        container.remove();
    }

    /// What the header frame of [`mount_header`] hands a test.
    struct HeaderFrame {
        _mounted: super::super::test_mount::Mounted,
        frame: web_sys::HtmlIFrameElement,
        inner: web_sys::Document,
        view: web_sys::Window,
        from_shell: ambre_bus::conduit::Receiver<LogicCommand>,
        docs: RwSignal<Vec<crate::landing::DocItem>>,
        selection: RwSignal<ambre_chrome::Selection>,
        fold: RwSignal<ambre_chrome::Fold>,
    }

    impl HeaderFrame {
        /// The first element `selector` names in the frame.
        fn el(&self, selector: &str) -> web_sys::Element {
            self.inner
                .query_selector(selector)
                .expect("a selector")
                .unwrap_or_else(|| panic!("{selector}"))
        }

        /// The computed value of `property` on the first element `selector`
        /// names.
        fn css(&self, selector: &str, property: &str) -> String {
            self.view
                .get_computed_style(&self.el(selector))
                .expect("a style")
                .expect("a computed style")
                .get_property_value(property)
                .expect("a value")
        }

        /// The rendered height of the first element `selector` names.
        fn height(&self, selector: &str) -> f64 {
            self.el(selector).get_bounding_client_rect().height()
        }

        fn shown(&self, selector: &str) -> bool {
            self.inner
                .query_selector(selector)
                .expect("a selector")
                .is_some_and(|el| {
                    self.view
                        .get_computed_style(&el)
                        .ok()
                        .flatten()
                        .and_then(|st| st.get_property_value("display").ok())
                        .is_some_and(|d| d != "none")
                })
        }
    }

    /// Mount the header of a Prose page in a shell frame of `width` pixels,
    /// under the theme and the shell stylesheet. The open document is named
    /// `name`, and two collaborators and the user have a session open on it.
    async fn mount_header(width: u32, name: Option<&str>) -> HeaderFrame {
        use wasm_bindgen::JsCast as _;
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let frame: web_sys::HtmlIFrameElement = page
            .create_element("iframe")
            .expect("a frame")
            .dyn_into()
            .expect("an iframe");
        let style = format!("width:{width}px;height:400px;border:0");
        frame.set_attribute("style", &style).expect("a style");
        page.body()
            .expect("a body")
            .append_child(&frame)
            .expect("appended");
        let inner = frame.content_document().expect("the frame's page");
        let sheet = inner.create_element("style").expect("a sheet");
        sheet.set_text_content(Some(&format!(
            "{}\n{}",
            ambre_canvas::theme::THEME_CSS,
            include_str!("../../styles.css")
        )));
        inner
            .head()
            .expect("a head")
            .append_child(&sheet)
            .expect("appended");
        let document_id = Id::<Document>::mint();
        let me = Id::<User>::mint();
        let (bruno, chloe) = (Id::<User>::mint(), Id::<User>::mint());
        let member = |user_id, name: &str| MemberInfo {
            user_id,
            display_name: ambre_core::Validated::parse(name).expect("a name"),
            email: "m@example.org".into(),
            role: Role::Editor,
            standing: ambre_bus::MemberStanding::Verified,
        };
        let members = RwSignal::new(vec![
            member(me, "Alice Martin"),
            member(bruno, "Bruno Roy"),
            member(chloe, "Chloe Henry"),
        ]);
        let peers = RwSignal::new(Some(crate::shell::DocPeers {
            document_id,
            // Chloe opened her session first: the stack still reads in the
            // order of the names (`CHROME-374`).
            users: vec![me, chloe, bruno],
        }));
        let docs = RwSignal::new(vec![crate::landing::DocItem {
            document_id,
            doc_type: DocType::Prose,
            name: name.map(|n| ambre_core::Validated::parse(n).expect("a name")),
            updated_at: None,
            member_count: ambre_core::Count::<ambre_core::Members>::ONE,
            role: ambre_bus::Role::Owner,
            owner: None,
            expires_at: None,
        }]);
        let selection = RwSignal::new(ambre_chrome::Selection::Empty);
        let fold = RwSignal::new(ambre_chrome::Fold::Rail);
        let (to_logic, from_shell) =
            ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                ambre_bus::conduit::ChannelSlots,
            >::of::<8>());
        let to_logic = crate::outbox::ShellOutbox::new(to_logic);
        let target: web_sys::HtmlElement = inner.body().expect("a body");
        let mounted = mount_owned(target, move || {
            view! {
                <leptos_router::components::Router>
                    <div class="ambre-shell">
                        <header class="ambre-header">
                            <ShellHeader
                                theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                                to_logic=to_logic.clone()
                                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                                toasts=Toasts::new()
                                chrome_status=RwSignal::new(ChromeStatus::default())
                                current_doc=RwSignal::new(Some(document_id))
                                share_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                settings_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                username=RwSignal::new(ambre_core::Validated::parse("Alice Martin").ok())
                                me=RwSignal::new(Some(me))
                                peers=peers
                                members=members
                                docs=docs
                                palette=palette_command(DocType::Prose)
                                table=ambre_prose::commands::COMMANDS
                                on_command=Callback::new(|_| {})
                                properties=Some((selection.into(), fold))
                            />
                        </header>
                    </div>
                </leptos_router::components::Router>
            }
        });
        leptos::task::tick().await;
        let _ = frame.offset_width();
        let view = frame.content_window().expect("the frame's window");
        HeaderFrame {
            _mounted: mounted,
            frame,
            inner,
            view,
            from_shell,
            docs,
            selection,
            fold,
        }
    }

    /// The desktop header takes the measures of the mockup. It is 48 px tall
    /// (`CHROME-261`), under a gradient mark (`CHROME-262`). The search field
    /// is 34 px on the sunken ground, with `Ctrl K` in a key cap
    /// (`CHROME-265`). Share is 32 px (`CHROME-266`). The avatar is 28 px,
    /// with white initials at weight 700 (`CHROME-267`). The two
    /// collaborators stand left of Share, each over the one before, and the
    /// user is not among them (`CHROME-264`).
    #[wasm_bindgen_test]
    async fn the_desktop_header_takes_the_measures_of_the_mockup() {
        let h = mount_header(1280, Some("Plan")).await;
        assert_eq!(h.height(".ambre-header"), 48.0);
        assert!(
            h.css(".ambre-mark", "background-image")
                .starts_with("linear-gradient"),
            "{}",
            h.css(".ambre-mark", "background-image")
        );
        assert_eq!(h.height(".ambre-command-search"), 34.0);
        let probe = h.inner.create_element("div").expect("a probe");
        probe
            .set_attribute("style", "background: var(--surface-2)")
            .expect("a style");
        h.inner
            .body()
            .expect("a body")
            .append_child(&probe)
            .expect("appended");
        let surface_2 = h
            .view
            .get_computed_style(&probe)
            .expect("a style")
            .expect("a computed style")
            .get_property_value("background-color")
            .expect("a value");
        assert_eq!(
            h.css(".ambre-command-search", "background-color"),
            surface_2
        );
        let cap = h.el(".ambre-command-search .ambre-kbd");
        assert_eq!(cap.text_content().as_deref(), Some("Ctrl+K"));
        assert_eq!(
            h.css(".ambre-command-search .ambre-kbd", "border-bottom-width"),
            "2px"
        );
        assert_eq!(h.height(".ambre-primary-button"), 32.0);
        let own = ".ambre-account-menu .ambre-avatar";
        assert_eq!(h.height(own), 28.0);
        // The initials take the ink that reads on the identity colour,
        // white or black (`PROFILE-010`).
        let channels: Vec<u8> = h
            .css(own, "background-color")
            .trim_start_matches("rgb(")
            .trim_end_matches(')')
            .split(", ")
            .filter_map(|c| c.parse().ok())
            .collect();
        let [r, g, b] = <[u8; 3]>::try_from(channels).expect("an opaque colour");
        let [ir, ig, ib] = ambre_core::Rgb::from_channels(r, g, b)
            .initials_ink()
            .channels();
        assert_eq!(h.css(own, "color"), format!("rgb({ir}, {ig}, {ib})"));
        assert_eq!(h.css(own, "font-weight"), "700");
        // The collaborators, before Share, the user left out.
        let end = h.el(".ambre-header-end");
        assert!(
            end.first_element_child()
                .is_some_and(|e| e.class_name().contains("ambre-peers"))
        );
        let peers = h
            .inner
            .query_selector_all(".ambre-peers .ambre-avatar")
            .expect("a selector");
        assert_eq!(peers.length(), 2);
        let text = |i| {
            peers
                .item(i)
                .and_then(|n| n.text_content())
                .unwrap_or_default()
        };
        assert_eq!([text(0), text(1)], ["BR".to_owned(), "CH".to_owned()]);
        assert_eq!(h.css(".ambre-peers .ambre-avatar", "margin-left"), "-8px");
        assert_eq!(h.height(".ambre-peers .ambre-avatar"), 28.0);
        let title = h
            .el(".ambre-peers")
            .get_attribute("title")
            .unwrap_or_default();
        assert!(
            title.contains("Bruno Roy") && title.contains("Chloe Henry"),
            "{title}"
        );
        assert!(!title.contains("Alice"), "{title}");
        // The avatar menu shows the address of the user under the name
        // (`CHROME-310`).
        h.el(".ambre-account-menu .ambre-header-menu-button")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        assert_eq!(
            h.el(".ambre-menu-who b + .ambre-menu-address")
                .text_content()
                .as_deref(),
            Some("m@example.org")
        );
        h.el(".ambre-menu-settings")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        // A desktop shows no properties button, whether the panel is folded
        // to its rail or open (`CHROME-385`).
        assert_eq!(h.fold.get_untracked(), ambre_chrome::Fold::Rail);
        assert!(!h.shown(".ambre-doc-props"), "none beside the rail");
        h.fold.set(ambre_chrome::Fold::Open);
        leptos::task::tick().await;
        assert!(!h.shown(".ambre-doc-props"), "none beside the open panel");
        // The dark theme asks the browser for its dark scheme, so a native
        // scroll bar draws dark (`CHROME-491`).
        let root = h.inner.document_element().expect("a root");
        assert_eq!(h.css("html", "color-scheme"), "normal");
        root.set_attribute("data-theme", "dark").expect("a theme");
        assert_eq!(h.css("html", "color-scheme"), "dark");
        root.remove_attribute("data-theme").expect("no theme");
        h.frame.remove();
    }

    /// A phone header drops the search field of a document, its sync state
    /// and Share (`CHROME-269`). While nothing is selected and the panel is
    /// folded, it shows the properties of the document. A press opens the
    /// context panel (`CHROME-268`), and the button stays beside the open
    /// panel, as the mockup draws it (`CHROME-378`).
    #[wasm_bindgen_test]
    async fn a_phone_header_drops_search_and_share_and_offers_the_properties() {
        use wasm_bindgen::JsCast as _;
        let h = mount_header(370, Some("Plan")).await;
        assert_eq!(h.height(".ambre-header"), 48.0);
        assert!(!h.shown(".ambre-command-search"), "no search field");
        assert!(!h.shown(".ambre-primary-button"), "no Share");
        assert!(!h.shown(".ambre-sync"), "no sync state");
        assert!(!h.shown(".ambre-peers"), "no collaborators (`CHROME-380`)");
        assert!(h.shown(".ambre-doc-name"));
        assert!(h.shown(".ambre-account-menu"));
        assert!(h.shown(".ambre-doc-props"));
        h.el(".ambre-doc-props")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        assert_eq!(h.fold.get_untracked(), ambre_chrome::Fold::Open);
        assert!(
            h.shown(".ambre-doc-props"),
            "a phone keeps it beside the open panel"
        );
        // A phone shows the chord of a header menu entry in its cap
        // (`CHROME-375`).
        h.el(".ambre-account-menu .ambre-header-menu-button")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        let cap = ".ambre-menu-settings .ambre-kbd";
        assert!(h.shown(cap), "the chord of Settings shows on a phone");
        assert_eq!(h.css(cap, "border-bottom-width"), "2px");
        h.el(".ambre-header-menu-backdrop")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .dispatch_event(&web_sys::PointerEvent::new("pointerdown").expect("an event"))
            .expect("dispatched");
        leptos::task::tick().await;
        h.fold.set(ambre_chrome::Fold::Rail);
        h.selection.set(ambre_chrome::Selection::Held);
        leptos::task::tick().await;
        assert!(!h.shown(".ambre-doc-props"), "a selection hides it");
        h.frame.remove();
    }

    /// The name of the document is edited in place (`CHROME-263`). Enter
    /// renames the document through the one rename of the list, and Escape
    /// restores the stored name. An unnamed document shows the placeholder
    /// as a hint, and a blur that typed nothing stores nothing.
    #[wasm_bindgen_test]
    async fn the_name_of_the_document_is_edited_in_place() {
        use wasm_bindgen::JsCast as _;
        let key = |input: &web_sys::HtmlInputElement, key: &str| {
            let init = web_sys::KeyboardEventInit::new();
            init.set_key(key);
            init.set_bubbles(true);
            let ev = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
                .expect("a key");
            input.dispatch_event(&ev).expect("dispatched");
        };
        let renames = |h: &HeaderFrame| {
            std::iter::from_fn(|| h.from_shell.try_recv().ok())
                .filter_map(|cmd| match cmd {
                    LogicCommand::Rest {
                        cmd: RestCommand::RenameDocument { name, .. },
                        ..
                    } => Some(name.into_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let h = mount_header(1280, Some("Plan")).await;
        let field: web_sys::HtmlInputElement = h.el(".ambre-doc-name").dyn_into().expect("a field");
        assert_eq!(field.value(), "Plan");
        field.focus().expect("focused");
        field.set_value("Minutes");
        key(&field, "Enter");
        leptos::task::tick().await;
        assert_eq!(renames(&h), ["Minutes".to_owned()]);
        assert_eq!(
            h.docs
                .with_untracked(|d| d[0].name.as_ref().map(|n| n.as_str().to_owned())),
            Some("Minutes".to_owned())
        );
        field.focus().expect("focused");
        field.set_value("Draft");
        key(&field, "Escape");
        leptos::task::tick().await;
        assert_eq!(field.value(), "Minutes", "Escape restores the stored name");
        assert!(renames(&h).is_empty());
        h.frame.remove();

        let h = mount_header(1280, None).await;
        let field: web_sys::HtmlInputElement = h.el(".ambre-doc-name").dyn_into().expect("a field");
        assert_eq!(field.value(), "");
        assert_eq!(
            field.placeholder(),
            ambre_chrome::ComposedName::untitled_hint()
        );
        field.focus().expect("focused");
        field.blur().expect("blurred");
        leptos::task::tick().await;
        assert!(renames(&h).is_empty(), "the placeholder is never stored");
        h.frame.remove();
    }

    /// Mount the start of the header and the search field in a frame of
    /// `width` pixels, under the shell stylesheet. Open the Ambre menu, then
    /// read whether the palette entry and the label of the field show. Open
    /// Export, then read whether its rows lie on the bottom edge as a sheet
    /// and whether the way home still shows beside them.
    async fn header_shown_at(width: u32) -> (bool, bool, bool, bool) {
        use wasm_bindgen::JsCast as _;
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let frame: web_sys::HtmlIFrameElement = page
            .create_element("iframe")
            .expect("a frame")
            .dyn_into()
            .expect("an iframe");
        let style = format!("width:{width}px;height:400px;border:0");
        frame.set_attribute("style", &style).expect("a style");
        page.body()
            .expect("a body")
            .append_child(&frame)
            .expect("appended");
        let inner = frame.content_document().expect("the frame's page");
        let sheet = inner.create_element("style").expect("a sheet");
        sheet.set_text_content(Some(include_str!("../../styles.css")));
        inner
            .head()
            .expect("a head")
            .append_child(&sheet)
            .expect("appended");
        let docs = RwSignal::new(Vec::new());
        let current_doc = RwSignal::new(None);
        let palette = palette_command(DocType::Trame);
        let on_command = Callback::new(|_| {});
        let _mounted = mount_owned(inner.body().expect("a body"), move || {
            view! {
                <leptos_router::components::Router>
                    <header class="ambre-header">
                        <HeaderTitle
                            docs=docs
                            current_doc=current_doc
                            palette=palette
                            table=trame_chrome::COMMANDS
                            on_command=on_command
                            about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                            file_menu=file_menu(DocType::Trame)
                        />
                        {palette.map(|command| view! { <ambre_chrome::CommandSearch command=command on_command=on_command /> })}
                    </header>
                </leptos_router::components::Router>
            }
        });
        let _ = frame.offset_width();
        inner
            .query_selector(".ambre-brand .ambre-header-menu-button")
            .expect("a selector")
            .expect("the Ambre menu button")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        let view = frame.content_window().expect("the frame's window");
        let shown = |selector: &str| {
            let el = inner
                .query_selector(selector)
                .expect("a selector")
                .unwrap_or_else(|| panic!("{selector}"));
            view.get_computed_style(&el)
                .expect("a style")
                .expect("a computed style")
                .get_property_value("display")
                .expect("a display")
                != "none"
        };
        let search = shown(".ambre-menu-search");
        let label = shown(".ambre-command-search-label");
        // The way home is one row of the menu, as tall as the next: no rule
        // of the home screen lays it out.
        let height = |selector: &str| {
            inner
                .query_selector(selector)
                .expect("a selector")
                .unwrap_or_else(|| panic!("{selector}"))
                .get_bounding_client_rect()
                .height()
        };
        let (home_row, new_row) = (height(".ambre-menu-home"), height(".ambre-menu-new"));
        assert!(
            (home_row - new_row).abs() < 1.0,
            "the way home is {home_row} px tall, the next row {new_row} px"
        );
        inner
            .query_selector(".ambre-menu-export")
            .expect("a selector")
            .expect("the Export entry")
            .dyn_ref::<web_sys::HtmlElement>()
            .expect("an element")
            .click();
        leptos::task::tick().await;
        let sheet = inner
            .query_selector(".ambre-export-menu")
            .expect("a selector")
            .expect("the Export rows");
        let style = view
            .get_computed_style(&sheet)
            .expect("a style")
            .expect("a computed style");
        let rect = sheet.get_bounding_client_rect();
        let on_edge = style.get_property_value("position").expect("a position") == "fixed"
            && (rect.bottom() - 400.0).abs() < 1.0
            && (rect.width() - f64::from(width)).abs() < 1.0;
        let home = shown(".ambre-menu-home");
        frame.remove();
        (search, label, on_edge, home)
    }

    /// On a phone the search field keeps its icon alone (`CHROME-240`), and
    /// the Ambre menu offers the palette (`CHROME-169`, `CHROME-297`). A
    /// tablet and a desktop show the field whole, and their menu leaves the
    /// entry to the field, as the mockup does. On a phone, Export lays its
    /// rows out as a sheet on the bottom edge, in place of the menu
    /// (`CHROME-302`). A wider window opens them beside the menu.
    #[wasm_bindgen_test]
    async fn a_phone_folds_the_search_field_and_offers_the_palette_in_the_menu() {
        assert_eq!(
            header_shown_at(400).await,
            (true, false, true, false),
            "a phone"
        );
        assert_eq!(
            header_shown_at(599).await,
            (true, false, true, false),
            "the widest phone"
        );
        assert_eq!(
            header_shown_at(600).await,
            (false, true, false, true),
            "a tablet"
        );
        assert_eq!(
            header_shown_at(1280).await,
            (false, true, false, true),
            "a desktop"
        );
    }

    /// Each application lays out its own rows (`CHROME-199`). The formula bar
    /// is Trame's alone. No application lays out the tab strip, since Trame's
    /// sheet tabs sit in the status bar (`CHROME-162`). No document page lays
    /// out a command bar. A Prose page and a Trame sheet format from the
    /// context panel (`CHROME-159`), and a board docks no bar of menus
    /// (`CHROME-160`).
    #[wasm_bindgen_test]
    fn the_formula_bar_is_trames_alone_and_no_page_has_a_command_bar() {
        use ambre_chrome::RowShown::{Absent, Shown};
        let rows = |kind| {
            let r = shell_rows(kind);
            (r.toolbar, r.formula_bar, r.tabs)
        };
        assert_eq!(rows(DocType::Trame), (Absent, Shown, Absent));
        assert_eq!(rows(DocType::Toile), (Absent, Absent, Absent));
        assert_eq!(rows(DocType::Prose), (Absent, Absent, Absent));
    }

    /// `TOILE-065`: a followed web address opens in a fresh tab that can neither
    /// reach back into this window nor learn where it came from. The page's own
    /// `open` is swapped for a recorder, so the test opens no tab.
    #[wasm_bindgen_test]
    fn a_web_address_opens_in_a_fresh_tab_with_no_opener_and_no_referrer() {
        let window = web_sys::window().expect("a window");
        let key = wasm_bindgen::JsValue::from_str("open");
        let original = js_sys::Reflect::get(&window, &key).expect("window.open");
        let recorder = js_sys::Function::new_with_args(
            "url, target, features",
            "globalThis.__ambreOpened = [url, target, features]; return null;",
        );
        js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
        let navigated = std::cell::Cell::new(false);
        follow_shell_nav(
            toile_chrome::ShellNav::Url("https://example.com/a".into()),
            &|_: &str, _| navigated.set(true),
            DocType::Toile,
        );
        js_sys::Reflect::set(&window, &key, &original).expect("open restored");
        let opened = js_sys::Reflect::get(&window, &"__ambreOpened".into()).expect("a record");
        let opened: Vec<String> = js_sys::Array::from(&opened)
            .iter()
            .filter_map(|v| v.as_string())
            .collect();
        assert_eq!(
            opened,
            ["https://example.com/a", "_blank", "noopener,noreferrer"]
        );
        assert!(!navigated.get(), "an address moved this tab");
    }

    /// Audit `P49`: a followed address that is no web address
    /// opens nothing, whatever reached the shell. The page's own `open` is
    /// swapped for a recorder, which stays empty.
    #[wasm_bindgen_test]
    fn an_address_that_is_no_web_address_opens_nothing() {
        let window = web_sys::window().expect("a window");
        let key = wasm_bindgen::JsValue::from_str("open");
        let original = js_sys::Reflect::get(&window, &key).expect("window.open");
        let recorder = js_sys::Function::new_with_args(
            "url",
            "globalThis.__ambreRefused = (globalThis.__ambreRefused || 0) + 1; return null;",
        );
        js_sys::Reflect::set(&window, &key, &recorder).expect("a writable open");
        for hostile in [
            "javascript:alert(1)",
            "file:///etc/passwd",
            "ms-officecmd:open",
            "https://exa mple.com",
        ] {
            follow_shell_nav(
                toile_chrome::ShellNav::Url(hostile.into()),
                &|_: &str, _| {},
                DocType::Toile,
            );
        }
        js_sys::Reflect::set(&window, &key, &original).expect("open restored");
        let opened = js_sys::Reflect::get(&window, &"__ambreRefused".into()).expect("a record");
        assert!(opened.is_undefined(), "an address opened a tab");
    }

    /// `TOILE-114`: a followed link to another Ambre document is opened by the
    /// shell's own router, at the document's path, and opens no tab.
    #[wasm_bindgen_test]
    fn a_document_link_is_opened_by_the_shells_router() {
        let document_id = Id::<Document>::mint();
        let to = std::cell::RefCell::new(Vec::new());
        follow_shell_nav(
            toile_chrome::ShellNav::Document {
                document_id,
                doc_type: DocType::Toile,
            },
            &|path: &str, _| to.borrow_mut().push(path.to_owned()),
            DocType::Toile,
        );
        assert_eq!(
            *to.borrow(),
            [crate::route::doc_path(DocType::Toile, document_id)]
        );
    }

    /// A Murmure header names Murmure after the mark, with no chevron (the Murmure layout spec).
    /// Its search field reads that it searches and goes to a channel. A Toile header names no
    /// application, keeps its chevron and the words of the shell.
    #[wasm_bindgen_test::wasm_bindgen_test]
    async fn a_murmure_header_names_murmure_and_goes_to_a_channel() {
        use wasm_bindgen::JsCast as _;
        let page = web_sys::window()
            .and_then(|w| w.document())
            .expect("a page");
        let read = |container: &web_sys::Element, selector: &str| {
            container
                .query_selector(selector)
                .expect("a selector")
                .and_then(|el| el.text_content())
        };
        for (booted, app, search) in [
            (
                DocType::Murmure,
                Some("\u{b7} Murmure"),
                "Search or go to\u{2026}",
            ),
            (
                DocType::Toile,
                None,
                ambre_chrome::commands::shown(&ambre_chrome::SEARCH_LABEL),
            ),
        ] {
            let container = page.create_element("div").expect("a container");
            page.body()
                .expect("a body")
                .append_child(&container)
                .expect("appended");
            let target: web_sys::HtmlElement = container.clone().dyn_into().expect("an element");
            let (to_logic, _from_shell) =
                ambre_bus::conduit::local::<LogicCommand>(ambre_core::Bounded::<
                    ambre_bus::conduit::ChannelSlots,
                >::of::<8>());
            let to_logic = crate::outbox::ShellOutbox::new(to_logic);
            let _mounted = mount_owned(target, move || {
                view! {
                    <leptos_router::components::Router>
                        <header class="ambre-header">
                            <ShellHeader
                                theme_ctl=ambre_canvas::ThemeControl::new(ambre_canvas::Theme::Light)
                                to_logic=to_logic.clone()
                                theme_sig=RwSignal::new(ambre_canvas::Theme::Light)
                                toasts=Toasts::new()
                                chrome_status=RwSignal::new(ChromeStatus::default())
                                current_doc=RwSignal::new(None)
                                share_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                about_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                settings_open=RwSignal::new(ambre_chrome::Openness::Closed)
                                username=RwSignal::new(None)
                                me=RwSignal::new(None)
                                peers=RwSignal::new(None)
                                members=RwSignal::new(Vec::new())
                                docs=RwSignal::new(Vec::new())
                                palette=palette_command(booted)
                                table=palette_table(booted)
                                on_command=Callback::new(|_| {})
                                booted=booted
                            />
                        </header>
                    </leptos_router::components::Router>
                }
            });
            leptos::task::tick().await;
            assert_eq!(read(&container, ".ambre-brand-app").as_deref(), app);
            let chevron = container
                .query_selector(".ambre-brand svg")
                .expect("a selector");
            assert_eq!(chevron.is_some(), app.is_none(), "{booted:?}");
            assert_eq!(
                read(&container, ".ambre-command-search-label").as_deref(),
                Some(search)
            );
            let field = container
                .query_selector(".ambre-command-search")
                .expect("a selector")
                .expect("the field");
            assert_eq!(field.get_attribute("aria-label").as_deref(), Some(search));
            container.remove();
        }
    }
}
