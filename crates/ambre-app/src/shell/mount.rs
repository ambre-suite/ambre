//! The mount of the shell. All reactive state is created under the mount
//! owner. The `!Send` handles go back out through the slots, which the
//! launcher reads once the mount returns.

use super::*;

/// Each application's relay, read back by the per-frame loop (`ARCH-018`).
pub(crate) type Relays = (
    trame_chrome::TrameRelay,
    toile_chrome::ToileRelay,
    ambre_murmure::chrome::MurmureRelay,
);

/// The slots the mount fills with the `!Send` handles it creates, for the
/// launcher to read back once the mount returns.
#[cfg_attr(test, derive(Clone))]
pub(crate) struct ShellSlots {
    pub(crate) store: Slot<CommandStates>,
    pub(crate) toile_store: Slot<CommandStates>,
    pub(crate) anchor: Slot<RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>>,
    pub(crate) toasts: Slot<Toasts>,
    pub(crate) user: Slot<RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>>,
    pub(crate) docs: Slot<RwSignal<Vec<DocItem>>>,
    pub(crate) members: Slot<RwSignal<Vec<MemberInfo>>>,
    pub(crate) devmode: Slot<RwSignal<Option<landing::SignInMode>>>,
    pub(crate) current_doc: Slot<RwSignal<Option<Id<Document>>>>,
    pub(crate) relays: Slot<Relays>,
    pub(crate) style: Slot<trame_chrome::StyleState>,
    pub(crate) chrome_status: Slot<RwSignal<ChromeStatus>>,
    pub(crate) commands: Slot<CommandPath>,
}

/// The collaborators with a session open on `document_id`, as its presence
/// last named them (`CHROME-264`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DocPeers {
    pub(crate) document_id: Id<Document>,
    pub(crate) users: Vec<Id<User>>,
}

/// The limits of the instance the last listing carried, for every view of
/// the shell (`SRV-377`).
#[derive(Clone, Copy)]
pub(crate) struct LimitsContext {
    pub(crate) limits: RwSignal<ambre_bus::InstanceLimits>,
    /// The document whose open failed under a retention (`CHROME-486`).
    pub(crate) gone: RwSignal<Option<ambre_core::id::Id<ambre_core::id::Document>>>,
}

/// The wiring of the shell: each channel, slot and signal the launcher
/// builds and the mount hands to the widget that reads it. The signals the
/// shell shares with a view travel as that view's own set.
pub(crate) struct ShellWiring {
    pub(crate) to_logic: crate::outbox::ShellOutbox,
    pub(crate) clipboard_paste: ambre_bus::conduit::Sender<ClipboardPaste>,
    pub(crate) raf: ambre_canvas::RafControl,
    pub(crate) theme_ctl: ambre_canvas::ThemeControl,
    pub(crate) account_settings: RwSignal<Option<ambre_client_core::UserSettings>>,
    pub(crate) boot_doc: Option<Id<Document>>,
    pub(crate) booted: ambre_bus::DocType,
    pub(crate) slots: ShellSlots,
    pub(crate) prose_figures: RwSignal<Option<ambre_prose::ui::state::StatusFigures>>,
    pub(crate) prose_zoom: RwSignal<Scale<ambre_core::Doc, ambre_core::View>>,
    pub(crate) prose_signals: crate::host::ProseSignals,
    pub(crate) tofu_prompt: RwSignal<Option<TofuPrompt>>,
    pub(crate) tofu_confirm: RwSignal<Option<TofuPrompt>>,
    pub(crate) opened_file: RwSignal<Option<platform::OpenedFile>>,
    pub(crate) keys: crate::account::KeysSignals,
    pub(crate) people: RwSignal<crate::people_form_state::State>,
    pub(crate) invite_link: RwSignal<Option<InviteLink>>,
    pub(crate) me: RwSignal<Option<Id<User>>>,
    /// The avatar pictures every face of the page reads (`PROFILE-001`).
    pub(crate) avatars: ambre_chrome::AvatarBook,
    pub(crate) peers: RwSignal<Option<crate::shell::DocPeers>>,
    pub(crate) gate: crate::keys_gate::KeysGate,
    /// What the home keeps for the session (`ambre-spec-launcher.md`).
    pub(crate) home: crate::home::HomeState,
    pub(crate) presenter_slide: RwSignal<SlidePosition>,
    pub(crate) presenter_notes: RwSignal<String>,
    pub(crate) presenter_frame: RwSignal<Option<Id<Frame>>>,
    pub(crate) broadcasting_toile: RwSignal<Broadcast>,
    /// Whether the next show starts live: the Live switch of the Present menu
    /// (`toile-presentation`).
    pub(crate) live_start_toile: RwSignal<Broadcast>,
    pub(crate) following_toile: RwSignal<Option<Id<User>>>,
    pub(crate) presenter_peer_toile: RwSignal<Option<Id<User>>>,
    pub(crate) perf_snap: RwSignal<ambre_canvas::PerfSnapshot>,
    pub(crate) sheets: RwSignal<Vec<SheetTab>>,
    /// The signals the shell shares with a sheet view.
    pub(crate) trame: ambre_trame::ui::TrameSignals,
    /// The signals the shell shares with a board view.
    pub(crate) toile: ambre_toile::ui::ToileSignals,
}

/// Mount the Leptos shell onto the page body: the persistent AppShell chrome
/// (which owns the `<canvas>`) plus the landing overlay shown on `/`. All
/// reactive state is created here (the mount owner) and published via the slots
/// so the imperative engine wiring in `main` can read it back.
///
/// The shell stands for as long as the handle does.
pub(crate) fn mount_shell(
    wiring: ShellWiring,
) -> leptos::mount::UnmountHandle<impl leptos::tachys::view::Mountable> {
    let ShellWiring {
        to_logic,
        clipboard_paste,
        raf,
        theme_ctl,
        account_settings,
        boot_doc,
        booted,
        slots,
        prose_figures,
        prose_zoom,
        prose_signals,
        tofu_prompt,
        tofu_confirm,
        opened_file,
        keys,
        people,
        invite_link,
        me,
        avatars,
        peers,
        gate,
        home,
        presenter_slide,
        presenter_notes,
        presenter_frame,
        broadcasting_toile,
        live_start_toile,
        following_toile,
        presenter_peer_toile,
        perf_snap,
        sheets,
        trame,
        toile,
    } = wiring;
    let ShellSlots {
        store: store_slot,
        toile_store: toile_store_slot,
        anchor: anchor_slot,
        toasts: toasts_slot,
        user: user_slot,
        docs: docs_slot,
        members: members_slot,
        devmode: devmode_slot,
        current_doc: current_doc_slot,
        relays: relays_slot,
        style: style_slot,
        chrome_status: chrome_status_slot,
        commands: commands_slot,
    } = slots;
    let ambre_trame::ui::TrameSignals {
        formula_ref,
        selection_ref,
        range_bar,
        object: trame_object,
        sheet_setup,
        formula_text,
        formula_action,
        live_edit,
        sel_stats,
        ctx_scope,
        zoom,
        look: grid_look,
        active_sheet,
        filter_active,
        place: trame_place,
        find: find_trame,
        view_cmd: trame_view_cmd,
        dropped: trame_dropped,
        cover: _,
        followed: trame_followed,
    } = trame;
    let ambre_toile::ui::ToileSignals {
        ctx_scope: toile_ctx_scope,
        menu_cmd: toile_menu_cmd,
        active_tool: toile_active_tool,
        cursor: toile_cursor,
        zoom: board_zoom,
        board: toile_board,
        sel_stats: sel_stats_toile,
        style_model: toile_style_model,
        panel_edits: toile_panel_edits,
        float_bar: toile_float_bar,
        comments: toile_comments,
        deck: toile_deck,
        dropped_file: toile_dropped_file,
        placed_embed: toile_placed_embed,
        set_link: toile_set_link,
        followed_link: toile_followed_link,
        present_mode: present_toile,
        find: find_toile,
        cover: shell_cover,
    } = toile;
    leptos::mount::mount_to(leptos::tachys::dom::body(), move || {
        // The store stays here (in the mount owner, NOT in the view): it is `Rc`
        // and the switchboard drives it. The shell sees only its toggle
        // signals (Send), so the `<Router>` subtree stays Send.
        let store = CommandStates::new(trame_chrome::COMMANDS.iter().map(|c| c.id));
        // Seed app-specific initial command states (Undo/Redo start disabled).
        trame_chrome::init_command_states(&store);
        let trame_toggles = trame_chrome::Toggles::from_store(&store);
        *store_slot.borrow_mut() = Some(store);
        // Toile's own store: the two Undo/Redo rows read its enabled signals,
        // fed by `ToileEvent::UndoState` through the launcher's relay.
        let toile_store = CommandStates::new(toile_chrome::COMMANDS.iter().map(|c| c.id));
        toile_chrome::init_command_states(&toile_store);
        let toile_toggles = toile_chrome::Toggles::from_store(&toile_store);
        *toile_store_slot.borrow_mut() = Some(toile_store);
        // A cell link a sheet followed leaves through the host's one opener
        // (`UI-THREAD-017`): the sheet hands the address over
        // and never opens it.
        Effect::new(move |_| {
            let Some(url) = trame_followed.get() else {
                return;
            };
            trame_followed.set(None);
            crate::host::open_address(&url);
        });
        let anchor_pos = RwSignal::new(None::<ambre_core::Point<ambre_core::Px<ambre_core::View>>>);
        *anchor_slot.borrow_mut() = Some(anchor_pos);
        let toasts = Toasts::new();
        *toasts_slot.borrow_mut() = Some(toasts);
        let username = RwSignal::new(None::<ambre_core::Validated<ambre_core::DisplayName>>);
        *user_slot.borrow_mut() = Some(username);
        let docs = RwSignal::new(Vec::<DocItem>::new());
        *docs_slot.borrow_mut() = Some(docs);
        let members = RwSignal::new(Vec::<MemberInfo>::new());
        *members_slot.borrow_mut() = Some(members);
        let dev_mode = RwSignal::new(None::<landing::SignInMode>);
        *devmode_slot.borrow_mut() = Some(dev_mode);
        let current_doc = RwSignal::new(boot_doc);
        *current_doc_slot.borrow_mut() = Some(current_doc);
        let filter_popover = RwSignal::new(None::<trame_chrome::FilterPopoverState>);
        let filter_values = RwSignal::new(Vec::<String>::new());
        // The multi-column sort dialog (`trame-sort`), which Trame's relay
        // opens on the Logic thread's reply.
        let sort_dialog = RwSignal::new(None::<trame_chrome::SortDialogState>);
        // Each application fills its panels from its own events, and turns
        // their intents into its own commands (`ARCH-018`). The switchboard
        // reads both back through the slot.
        let trame_locale = RwSignal::new(None::<ambre_trame::ui::locale::LocaleView>);
        let hidden_sheets = RwSignal::new(Vec::new());
        let trame_relay = trame_chrome::TrameRelay {
            sort_dialog,
            filter_popover,
            filter_values,
            sheets,
            hidden_sheets,
            sel_stats,
            locale: trame_locale,
            threads: RwSignal::new(Vec::new()),
            data: trame_chrome::DataSignals {
                sheets,
                hidden_sheets,
                object: trame_object,
                ..trame_chrome::DataSignals::new()
            },
        };
        let toile_relay = toile_chrome::ToileRelay {
            sel_stats: sel_stats_toile,
            presenter_slide,
            presenter_notes,
            presenter_frame,
            broadcasting: broadcasting_toile,
            live_start: live_start_toile,
            following: following_toile,
            presenter_peer: presenter_peer_toile,
        };
        let murmure_relay = ambre_murmure::chrome::MurmureRelay::new();
        *relays_slot.borrow_mut() = Some((trame_relay, toile_relay, murmure_relay));
        let style_state = trame_chrome::StyleState::new();
        *style_slot.borrow_mut() = Some(style_state);
        // Boot directly into a document => start hydrating; the landing route
        // clears it on first poll. `connected` starts false until the first
        // `ConnectionStatus` lands.
        let chrome_status = RwSignal::new(ChromeStatus {
            hydrating: if boot_doc.is_some() {
                Hydration::Hydrating
            } else {
                Hydration::Idle
            },
            connected: ambre_core::LinkState::Disconnected,
            held: crate::CapHold::Clear,
            gone: None,
            refused: None,
            saves: crate::chrome_status::Saves::Kept,
        });
        *chrome_status_slot.borrow_mut() = Some(chrome_status);

        // The command path (`ARCH-018`): the booted application's handler, and
        // what the shell needs to perform its answers. The keyboard listener
        // reads it back through the slot.
        let toile_dialogs = toile_chrome::ToileDialogs::new();
        let handler = if booted == ambre_bus::DocType::Toile {
            AppHandler::Toile(toile_chrome::ToileHandler {
                find: find_toile,
                tool: toile_active_tool,
                menu_cmd: toile_menu_cmd,
                dropped: toile_dropped_file,
                toasts,
                dialogs: toile_dialogs,
                scope: toile_ctx_scope,
                live_start: live_start_toile,
            })
        } else if booted == ambre_bus::DocType::Prose {
            AppHandler::Prose(ambre_prose::chrome::ProseHandler::new(
                prose_signals,
                || ambre_core::Instant::<ambre_core::Authored>::new(js_sys::Date::now() as u64),
                // The session's zone, by its IANA name, as the browser
                // resolves it. A name the browser does not give reads as UTC.
                || {
                    let format = js_sys::Intl::DateTimeFormat::new(
                        &js_sys::Array::new(),
                        &js_sys::Object::new(),
                    );
                    js_sys::Reflect::get(&format.resolved_options(), &"timeZone".into())
                        .ok()
                        .and_then(|name| name.as_string())
                        .and_then(|name| ambre_prose::message::TimeZone::named(name).ok())
                        .unwrap_or_default()
                },
            ))
        } else if booted == ambre_bus::DocType::Murmure {
            AppHandler::Murmure(ambre_murmure::chrome::MurmureHandler {
                relay: murmure_relay,
                send: commands::murmure_send(to_logic.clone()),
                now: Callback::new(|()| {
                    ambre_core::Instant::<ambre_core::Authored>::new(js_sys::Date::now() as u64)
                }),
            })
        } else {
            AppHandler::Trame(trame_chrome::TrameHandler {
                find: find_trame,
                filter_popover,
                filter_values,
                style: style_state,
                anchor: anchor_pos,
                view_cmd: trame_view_cmd,
                sheets,
                data: trame_relay.data,
            })
        };
        let commands = CommandPath {
            handler,
            current_doc,
            access: app_root::page_access(
                booted,
                prose_signals,
                trame_chrome::Reads {
                    place: trame_place,
                    history: trame_toggles,
                    filter: filter_active,
                    setup: sheet_setup,
                    style: style_state,
                },
                toile_chrome::Reads {
                    scope: toile_ctx_scope,
                    history: toile_toggles,
                    tool: toile_active_tool,
                    zoom: board_zoom,
                    board: toile_board,
                },
                murmure_relay,
            ),
            role: RwSignal::new(ambre_chrome::Writing::Allowed),
            versions: RwSignal::new(Default::default()),
            left_version: StoredValue::new(None),
            page: leptos::prelude::Owner::current()
                .unwrap_or_default()
                .downgrade(),
            docs,
            to_logic: to_logic.clone(),
            canvas: StoredValue::new_local(None),
            clipboard_paste,
            toasts,
            chrome_status,
            trash: home.trash,
            refusal: StoredValue::new(None),
            palette_open: RwSignal::new(ambre_chrome::Openness::Closed),
            seal_open: RwSignal::new(ambre_chrome::Openness::Closed),
            seal_refusal: RwSignal::new(None),
            options: RwSignal::new_local(None),
        };
        *commands_slot.borrow_mut() = Some(commands.clone());

        // Every modal suspends the frame loop while open (`CHROME-011`).
        // `Dialog` takes and releases this hold; no caller wires the loop.
        provide_context(ambre_chrome::ModalHold::new(move |held| {
            if held {
                raf.hold();
            } else {
                raf.release();
            }
        }));

        // Provide the wiring via context rather than as a prop: `<Router>`'s
        // children must be `Fn` (re-runnable), so the children closure cannot
        // consume a moved `wiring`. `AppRoot` clones it back out of context.
        // One book of pictures for every face of the page (`PROFILE-001`).
        provide_context(avatars);
        provide_context(crate::creating::Creator {
            to_logic: to_logic.clone(),
            toasts,
            pending: home.creating,
        });
        // The devices the settings dialog lists (`CHROME-679`).
        provide_context(home.devices);
        provide_context(home.deletion);
        // The limits of the instance, which the avatar menu and the header of
        // every page read (`CHROME-479`, `CHROME-484`).
        provide_context(LimitsContext {
            limits: home.limits,
            gone: home.gone,
        });
        provide_context(Wiring {
            to_logic,
            theme_ctl,
            account_settings,
            toile_toggles,
            trame_toggles,
            trame_dropped,
            style_state,
            toasts,
            username,
            docs,
            members,
            dev_mode,
            current_doc,
            filter_popover,
            filter_values,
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
            live_edit,
            tofu_prompt,
            tofu_confirm,
            opened_file,
            keys,
            people,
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
            live_start_toile,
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
            toile_panel_edits,
            toile_board,
            toile_float_bar,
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
        });

        view! {
            <Router>
                <AppRoot />
            </Router>
        }
    })
}
