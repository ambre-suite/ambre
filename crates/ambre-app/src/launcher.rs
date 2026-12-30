//! The boot of the client: the Logic thread, the Sync worker, the shell and
//! the relay of the frame loop. The driver reads the outbox flush of that
//! relay in this file (`BUS-036`).
//
// layout-exception: `main` is one function of about 1200 lines, whose relay
// the driver reads in this file.

use super::*;

// The start attribute is gated out under `cfg(test)`. The wasm-bindgen-test
// harness generates its own entry point, which collides with this one ("entry
// symbol `main` declared multiple times"). The function stays in the test build,
// so the test build compiles and lints the boot path it reaches. None of that
// path then reads as dead code. No test calls it.
/// Boot the client: the Logic thread, the Sync worker and the shell.
///
/// # Panics
///
/// When the browser refuses a thread or the page lacks its mount points.
#[expect(
    clippy::expect_used,
    reason = "the boot spawns the threads the page runs on, which has no fallback page"
)]
#[cfg(target_arch = "wasm32")]
#[cfg_attr(not(test), wasm_bindgen(start))]
pub fn main() {
    // Our crates log at the build's level, and every dependency at WARN
    // alone. Loro logs its encoding at INFO on each snapshot. The subscriber
    // turns every event into a console line and a timing mark. On the Logic
    // thread, that was most of a keystroke's pass
    // (`ambre-spec-budgets.md` section 1). Timing marks are a debug aid, so a
    // release build does not stamp them.
    let build = console_trace::Build::CURRENT;
    let _ = tracing::subscriber::set_global_default(console_trace::ConsoleTrace::new(build));
    std::panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        let msg = info.to_string();
        // Latch the canvas fatal screen. Works from any thread sharing this
        // instance's memory (UI/Logic). A Logic-thread panic has no `window`,
        // so the JS overlay below cannot fire. The UI thread's rAF loop is
        // still alive, and will paint the terminal screen from this latch.
        ambre_canvas::signal_fatal(&msg);
        // Notify the page that the WASM application has suffered an
        // unrecoverable panic (panic=abort, so no graceful shutdown).
        if let Some(window) = web_sys::window()
            && let Ok(f) = js_sys::Reflect::get(&window, &"ambreFatal".into())
            && let Ok(f) = f.dyn_into::<js_sys::Function>()
        {
            let _ = f.call1(&window, &msg.into());
        }
    }));

    // A test build serves the gallery of the visual system at its own path,
    // with no thread behind it.
    #[cfg(feature = "chrome-gallery")]
    if gallery::mount_if_asked() == gallery::Mounted::Yes {
        return;
    }

    // Inter-thread queues (`ambre_bus::conduit`, in this Main instance's shared heap).
    //   UI    --LogicCommand--> Logic      Logic --UiEvent--> UI
    //   Logic --SyncCommand---> [main relay] --postMessage--> Sync worker
    //   Sync worker --postMessage--> [main relay] --LogicEvent--> Logic
    //
    // Bounded (backpressure), and lock-free (`ARCH-020`). The UI runs on the page
    // main thread, where the browser refuses `Atomics.wait`. So every end it holds
    // only tries (`ARCH-021`): a lossy send drops on `Full`, a lossless one is held.
    // Logic parks on `logic_bell`, which every channel into it rings (`ARCH-022`),
    // and parks on a full outbound channel until the relay drains it (`ARCH-023`).
    // The Logic<->Sync halves on the main side (`logic_to_sync_rx`,
    // `sync_to_logic_tx`) are owned by the switchboard below, NOT by a worker.
    let logic_bell = conduit::Doorbell::new();
    let (ui_to_logic_tx, ui_to_logic_rx) =
        conduit::to_worker::<LogicCommand>(CHANNEL_CAPACITY, &logic_bell);
    // The launcher's one writer on that queue. Every sender without a frame of
    // its own goes through it, and the views take their ports from it. The raw
    // sender moves in here, so nothing else in the launcher names it
    // (`BUS-035`).
    let shell_outbox = outbox::ShellOutbox::new(ui_to_logic_tx);
    let (logic_to_ui_tx, logic_to_ui_rx) =
        conduit::to_main::<UiEvent>(CHANNEL_CAPACITY, &logic_bell);
    let (logic_to_sync_tx, logic_to_sync_rx) =
        conduit::to_main::<SyncCommand>(CHANNEL_CAPACITY, &logic_bell);
    let (sync_to_logic_tx, sync_to_logic_rx) =
        conduit::to_worker::<LogicEvent>(CHANNEL_CAPACITY, &logic_bell);
    // What the Sync -> Logic channel could not take yet, re-offered each frame.
    let sync_inbox: SyncInbox = Rc::new(RefCell::new(conduit::Backlog::with_marks(
        sync_to_logic_tx,
        SYNC_INBOX_MARKS,
    )));
    // Logic -> Main, carrying document snapshots and deltas for local
    // persistence. The Main thread owns the IndexedDB store (its callbacks need a
    // live event loop, which the blocking Logic loop cannot offer). It drains
    // this in `pre_frame`.
    let (logic_to_persist_tx, logic_to_persist_rx) = conduit::to_main::<(
        Id<Document>,
        ambre_logic::PersistWrite,
    )>(CHANNEL_CAPACITY, &logic_bell);

    // Dispatcher -> canvas view: the content event stream, forwarded after the
    // dispatcher has mirrored command-state events into the chrome. The view
    // fan-out below owns its one sender, so every write to a view queue takes
    // one path. What a full queue refuses waits there (`BUS-038`, `BUS-039`).
    let (view_tx, view_rx) = conduit::local::<UiEvent>(CHANNEL_CAPACITY);

    // Per-document Logic->UI fan-out for nested `doc_embed` children. A child
    // view built by `make_child` (below) registers a demultiplexed sender here.
    // The switchboard routes every doc-tagged event whose `document_id` is a
    // live child to those queues, instead of the main view's queue. So a
    // child's stream never reaches the parent view (which ignores
    // `document_id`). Dropping a child drops its receiver, so the switchboard
    // reclaims that slot on its next send to it.
    //
    // A LIST of senders per document, not one. Two embeds of a single document
    // are two views (the Toile embeds spec), each with its own queue, and both must
    // see the document's events. One slot per document had the second
    // registration evict the first, leaving that embed painting a view nothing
    // fed. The fan-out also holds what a view's queue could not take yet.
    let view_fan_out = Rc::new(switchboard::ViewFanOut::new(view_tx));

    // Command keymap (the keyboard view of the registry). The active app binds
    // its own chords -- the launcher names none. Populated once the boot document
    // type is resolved below (Toile binds a different, smaller set than Trame).
    let mut keymap = Keymap::new();

    // Handle to the canvas rAF loop, so a fullscreen modal -- or the landing
    // overlay covering the canvas -- can freeze it.
    let raf = ambre_canvas::RafControl::new();

    // Canvas->DOM selection anchor: the view publishes the active cell's screen
    // position, and the dispatcher mirrors it into the chrome's `anchor_pos`
    // signal. The floating selection toolbar transform-syncs onto it.
    let anchor_pub = ambre_canvas::AnchorPublisher::new();

    // Canvas->DOM perf signal: the view publishes the per-frame perf snapshot
    // (fps + timings), the dispatcher mirrors it into the `perf_snap` signal the
    // status bar renders. The HUD left the wgpu overlay (`trame-status-bar`)
    // -- no point shaping debug glyphs on the GPU every frame.
    let perf_pub = ambre_canvas::PerfPublisher::new();

    // Canvas->DOM filter-open signal (`trame-shared-filter`): the view raises this
    // one-shot intent when an in-canvas autofilter button is clicked. The switchboard consumes it (after mirroring the anchor) and opens the DOM
    // FilterPopover through the same path as the context-menu "Filter by column"
    // entry. So there is one filter code path with two entry points.
    let filter_open_pub = ambre_canvas::FilterOpenPublisher::new();
    // The arrow of a list cell, or Alt+Down, raises the same kind of one-shot
    // intent: it carries where the dropdown of values opens.
    let list_open_pub = ambre_canvas::ListOpenPublisher::new();

    // Canvas->DOM busy signal (`BUS-016`): the active view raises this level
    // while its lossless outbox holds a command the Logic thread has not taken.
    // The view refuses input for as long as it is up, so the shell owes the user
    // a reason. One publisher covers the session: an embedded child sends on the
    // same signal as its host board, so both meet the same saturation.
    let busy_pub = ambre_canvas::BusyPublisher::new();
    // Canvas->DOM notices: what a board view must tell the user and cannot show
    // on the board, such as an edit lost with its element. An embedded child
    // queues on the same publisher as its host board.
    let notice_pub = ambre_canvas::NoticePublisher::new();

    // Formula bar signals (HTML input -> TrameView sync). RwSignal is Copy, so
    // we create them once and pass clones to both TrameView and the Leptos shell.
    let formula_ref = RwSignal::new(String::new());
    let selection_ref = RwSignal::new(ambre_trame::ui::panel::PanelSelection::default());
    let range_bar = RwSignal::new(None);
    let object = RwSignal::new(None);
    let sheet_setup = RwSignal::new(None);
    let formula_text = RwSignal::new(String::new());
    let formula_action = RwSignal::new(None::<FormulaAction>);
    let live_edit = RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed);

    // TOFU share-dialog signals (`ambre-spec-key-verification.md`), created here in the
    // launcher owner and shared with both `AppRoot` (dialog) and the switchboard (trust decision + phase-2 dispatch).
    let tofu_prompt = RwSignal::new(None::<TofuPrompt>);
    let tofu_confirm = RwSignal::new(None::<TofuPrompt>);
    let opened_file = RwSignal::new(None::<platform::OpenedFile>);
    let keys = account::KeysSignals::new();
    let people = RwSignal::new(people_form_state::State::default());
    let invite_link = RwSignal::new(None::<shell::InviteLink>);
    let me = RwSignal::new(None::<Id<User>>);
    // The avatar pictures of the page, which the painter fills from the
    // events (`PROFILE-001`).
    let avatar_book = ambre_chrome::AvatarBook::new();
    let peers = RwSignal::new(None::<shell::DocPeers>);
    let gate = keys_gate::KeysGate::new();
    let home_state = home::HomeState::new();

    // Status-bar signals (`trame-status-bar`): selection aggregates, set from the
    // `SelectionStats` event and cleared by the view on a single cell. Also the
    // live perf snapshot pumped from `perf_pub` below.
    let sel_stats = RwSignal::new(None::<trame_chrome::SelStats>);
    // Toile selection aggregates (toile-status-bar): element count + world bounds,
    // mirrored from `ToileEvent::SelectionStats`. Cleared to `None` on an empty
    // selection so the band shows only the zoom chip.
    let sel_stats_toile = RwSignal::new(None::<toile_chrome::SelStats>);
    // The find counters of both applications. The view keeps the match set,
    // so it alone writes them (`UI-THREAD-003`).
    // Presenter overlay panel signals (toile-presentation). The board view
    // publishes the mode; the switchboard fills the slide signals from the
    // enriched `SlideChanged`. Created here and passed to the shell.
    let present_toile = RwSignal::new(PresentMode::Editing);
    let presenter_slide = RwSignal::new(SlidePosition::default());
    let presenter_notes = RwSignal::new(String::new());
    let presenter_frame = RwSignal::new(None::<Id<Frame>>);
    // "Follow presenter" role signals (toile-presentation), mirrored from the
    // `PresentBroadcastChanged` / `FollowingChanged` events and from a peer's
    // broadcasting presence. `presenter_peer_toile` is the latest peer seen
    // broadcasting a slide; it drives the panel's Follow affordance.
    let broadcasting_toile = RwSignal::new(Broadcast::Private);
    // The Live switch of the Present menu: a show starts live (`toile-presentation`).
    let live_start_toile = RwSignal::new(Broadcast::Broadcasting);
    let following_toile = RwSignal::new(None::<Id<User>>);
    let presenter_peer_toile = RwSignal::new(None::<Id<User>>);
    let perf_snap = RwSignal::new(ambre_canvas::PerfSnapshot::default());

    // Sheet-tab strip model (`trame-sheets`): mirrored from `TrameEvent::SheetList`
    // by the relay below and fed to the DOM `SheetTabs` slot (off the canvas now).
    let sheets = RwSignal::new(Vec::<SheetTab>::new());
    let active_sheet = RwSignal::new(Id::<Sheet>::from_text(String::new()));
    // Grid zoom factor selected in the status-bar menu (`trame-status-bar`),
    // polled by the canvas view each frame. Defaults to 100%.
    let zoom = RwSignal::new(Scale::<Doc, View>::ONE);
    // The gridlines and the headers of the grid, both shown at first
    // (`CHROME-276`), polled by the canvas view like the zoom.
    let grid_look = RwSignal::new(ambre_trame::ui::grid::GridLook::default());
    // Board zoom factor of the Toile camera (`toile-status-bar`). Defaults to 100%.
    let board_zoom = RwSignal::new(Scale::<Board, View>::ONE);

    // Context-menu scope (`trame-context-menu`): the view sets it per right-click
    // (cell vs header) before the DOM `contextmenu` listener opens the menu. The
    // shell derives the menu layout from it. Created here (like the formula
    // signals) so both the view and the Leptos shell share the one signal.
    let ctx_scope = RwSignal::new(trame_chrome::MenuScope::default());
    // Active-filter flag (`trame-shared-filter`), published by the view on the
    // Logic thread's FilterApplied/FilterCleared. Drives the context menu's dynamic filter entry.
    let filter_active = RwSignal::new(trame_chrome::SheetFilter::Unfiltered);

    // Toile context-menu bridge (`toile-menus`): the canvas view publishes the
    // selection scope on each right-click. The DOM menu reads it to build its
    // entries. It writes the chosen `StaticKey<Commands>` back for the view to resolve
    // against its (UI-only) selection. Created here so the view and the Leptos
    // shell share the one pair of signals, exactly like Trame's `ctx_scope`.
    let toile_ctx_scope = RwSignal::new(ambre_toile::ui::menu::CtxScope::default());
    let toile_menu_cmd = RwSignal::new(None::<ambre_core::StaticKey<ambre_core::Commands>>);
    // Toile active tool (`toile-tools`): shared by the DOM tool palette,
    // the keyboard tool chords and the canvas view, exactly like the context-menu
    // pair above. Starts on the default tool (Select).
    let toile_active_tool = RwSignal::new(ambre_toile::ui::Tool::default());
    // Toile canvas cursor (`toile-tools`): the view publishes the
    // position-dependent cursor here (directional resize on a selection edge, grab
    // on the rotate handle). `None` falls back to the tool's base cursor.
    let toile_cursor = RwSignal::new(None::<ambre_toile::ui::palette::CanvasCursor>);
    // Toile style inspector (`toile-styles`): the view publishes the selection's
    // common style into `toile_style_model`. It drains the one-field writes of
    // the panel and of the selection bar from `toile_panel_edits`.
    let toile_style_model = RwSignal::new(None::<toile_chrome::StyleModel>);
    let toile_panel_edits = RwSignal::new(Vec::<ambre_toile::ui::panel::PanelEdit>::new());
    let toile_board = RwSignal::new(ambre_toile::ui::grid::BoardLook::default());
    // Floating selection toolbar (`toile-styles`): the view republishes its placement
    // into `toile_float_bar` each frame.
    let toile_float_bar = RwSignal::new(None::<toile_chrome::FloatBar>);
    // Each floating surface of the shell measures what it covers; a fit reads
    // it (`CHROME-171`, `ZOOM-011`). One cover per page.
    let shell_cover = RwSignal::new(ambre_client_core::cover::Cover::default());
    // Comments (`toile-comments`): the panel and the drop composer read what
    // the view published. They write back one intent at a time, the same seam
    // as the panel's model / edits pair.
    let toile_comments = toile_chrome::CommentSignals {
        panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        list: RwSignal::new(Vec::new()),
        open: RwSignal::new(None),
        draft: RwSignal::new(None),
        intent: RwSignal::new(None),
    };
    // The deck (`toile-presentation`): the panel renders the frames the view
    // read back and answers with one order edit at a time.
    let toile_deck = toile_chrome::DeckSignals {
        panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        view: RwSignal::new(Default::default()),
        intent: RwSignal::new(None),
        show_bar: RwSignal::new(Default::default()),
        show_intent: RwSignal::new(None),
        motion: RwSignal::new(Default::default()),
        presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::new(Default::default()),
    };
    // Interop (`toile-import-export`): the shell reads the file, the view lands
    // it where the user dropped it.
    let toile_dropped_file = RwSignal::new(None::<toile_chrome::DroppedFile>);
    // Embeds (`toile-embeds`): the shell owns the address dialog and the document
    // picker, the view lands the answer on the board.
    let toile_placed_embed = RwSignal::new(None::<toile_chrome::PlacedEmbed>);
    // The link pair (`toile-links`): the chooser's answer goes down to the view,
    // and a follow the board cannot perform comes back up to the shell.
    let toile_set_link = RwSignal::new(None::<toile_chrome::LinkEdit>);
    let toile_followed_link = RwSignal::new(None::<toile_chrome::ShellNav>);
    // A followed cell link (`UI-THREAD-017`): the sheet hands the address up,
    // and the shell opens it through the host. A sheet embedded in a board
    // hands it to the same signal.
    let trame_followed = RwSignal::new(None::<ambre_core::LinkUrl>);
    // Each set the shell shares with one view, handed to both.
    let trame_signals = ambre_trame::ui::TrameSignals {
        formula_ref,
        selection_ref,
        range_bar,
        object,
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
        place: RwSignal::new(ambre_trame::ui::why_off::Place::default()),
        find: trame_chrome::find_port(),
        view_cmd: RwSignal::new(None),
        dropped: RwSignal::new(None),
        cover: shell_cover,
        followed: trame_followed,
    };
    let toile_signals = ambre_toile::ui::ToileSignals {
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
        find: toile_chrome::BoardFind::new(),
        cover: shell_cover,
    };

    // Design tokens: inject the generated CSS custom properties (theme.css).
    // Boot the theme of the boot hint, read with no wait, or the theme the
    // system asks for without one (`SETTINGS-032`, `SETTINGS-034`,
    // `UI-THREAD-065`). `theme_ctl` is the single source of truth for the
    // active scheme, shared with the chrome toggle and the canvas view.
    let theme_ctl = ambre_canvas::ThemeControl::new(settings_view::boot_theme(
        platform::boot_hint().as_ref(),
        platform::boot_theme(platform::system_scheme()),
    ));
    inject_theme(theme_ctl.get());
    // The interface language of the boot hint, or the browser's, set before
    // the first frame so no label shows in another (`SETTINGS-033`).
    ambre_chrome::set_language(settings_view::boot_language(
        platform::boot_hint().as_ref(),
        &platform::browser_language(),
    ));
    // The settings of the account, which the header and the panel follow
    // when another device moves them. None before the settings answer.
    let account_settings = RwSignal::new(None);
    // The handle the settings of the account move the theme through.
    let settings_theme = theme_ctl.clone();

    // Resolve the boot route once. `/` is the landing (document list); a
    // `/trame/<id>` deep-link boots straight onto that document. After boot the
    // route is a CLIENT concern (leptos_router), no longer re-read here.
    let boot_route = route::current();
    // The routed document with its type (`/trame/<id>` -> (Trame, id)), kept for
    // the local restore. That restore must materialise the doc with the right
    // type if it wins the startup race against `OpenDocument`.
    // A Murmure page binds no document, so it restores and opens none.
    let boot_doc_typed = boot_route.document();
    let boot_doc = boot_doc_typed.map(|(_, id)| id);
    // Cross-type in-session navigation reloads the page (the `DocSwitcher` only
    // swaps the id within one `AppView`). So the booted app kind is fixed here,
    // and gates both the render view (below) and the app-specific chrome (Find
    // panel, keymap). Toile binds its own, smaller chord set.
    let booted = route::booted_kind(&boot_route);
    // The page before this one may have created the document (`CHROME-750`).
    creating::arrive(boot_route.doc().map(|(_, id)| id));
    // The one read of the keyboard, for the chords of a text (`UI-THREAD-097`).
    let _ = ambre_chrome::commands::set_keyboard(platform::keyboard());
    let boot_is_murmure = booted == ambre_bus::DocType::Murmure;
    // The status bar slot the Prose view fills with its five figures.
    let prose_figures = RwSignal::new(None::<ambre_prose::ui::state::StatusFigures>);
    // The page zoom the Prose chip and the Prose view share. Defaults to 100%.
    let prose_zoom = RwSignal::new(Scale::<Doc, View>::ONE);
    let prose_signals = host::ProseSignals::new();
    match booted {
        ambre_bus::DocType::Toile => toile_chrome::bind_keys(&mut keymap),
        ambre_bus::DocType::Prose => ambre_prose::ui::commands::bind_keys(&mut keymap),
        ambre_bus::DocType::Murmure => ambre_murmure::ui::commands::bind_keys(&mut keymap),
        ambre_bus::DocType::Trame => trame_chrome::bind_keys(&mut keymap),
        // No route boots the settings document (`route::parse`).
        ambre_bus::DocType::Settings => {}
    }
    // The canvas needs a document from frame 0. Boot onto the routed one, or a
    // throwaway id on the landing route. The canvas is hidden there, and the
    // route effect swaps it to the real document on the first navigation.
    let initial_doc = boot_doc.unwrap_or_else(Id::mint);

    // Spawn the Logic thread (shares this instance's memory). Owns the UI/Sync
    // halves of its queues. The Sync-bound half (`logic_to_sync_tx`) is relayed
    // to the Sync worker by the per-frame loop, and `sync_to_logic_tx` is fed by
    // the worker's onmessage handler.
    // The converter thread runs the conversions the Logic thread must never
    // wait on: today a JPEG decode (`ARCH-097`). Its answers ring the Logic
    // thread's bell. A thread that does not spawn is no fatal error: every
    // job fails as a module that did not load (`ARCH-100`).
    //
    // The boot spawns no converter thread. The Logic thread keeps the
    // spawner: the first job spawns the first thread (`ARCH-112`), and a
    // thread that stops answering is replaced (`ARCH-108`). A spawn from the
    // Logic worker posts to this thread, which creates the worker.
    // Every spawn, the first and the respawns of `ARCH-108` alike, loads
    // the shipped thread script, never a `blob:` address (`SRV-260`).
    platform::name_thread_script();
    let converter_threads = ambre_logic::converter_thread::ConverterThreads::on_demand(
        ambre_logic::converter_thread::ConverterSpawner::over_threads(logic_bell.clone()),
    );
    wasm_thread::Builder::new()
        .name("logic".to_owned())
        .spawn(move || {
            ambre_logic::run(
                logic_bell,
                ui_to_logic_rx,
                logic_to_ui_tx,
                logic_to_sync_tx,
                sync_to_logic_rx,
                logic_to_persist_tx,
                converter_threads,
            );
        })
        .expect("spawn Logic thread");

    // Eagerly fetch the base fonts and seed the Logic thread's PDF-export
    // FontContext (`toile-pdf-export`). The Logic worker cannot fetch: it blocks
    // on its inbound selector and has no browser event loop. So the Main thread,
    // which has both, fetches on its behalf and ships the raw bytes across as
    // `LogicCommand::LoadFonts`. Fire-and-forget on a `spawn_local`: export
    // happens far later, and a slow fetch must not stall boot.
    // The reader's own locale, read from the device before the first open, so
    // a document reads and seeds under it (`LOCALE-015`, `LOCALE-019`).
    let _ = shell_outbox.send(LogicCommand::SetReaderLocale {
        reader: platform::reader_locale(),
    });
    {
        let fonts_tx = shell_outbox.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let faces = ambre_canvas::fonts::fetch_base_font_faces().await;
            host::send_faces(&fonts_tx, faces);
        });
    }

    // Dev-only multi-user testing: `?user=<name>` in the page URL authenticates as
    // that user (created on the fly server-side, keys derived deterministically
    // from the name). Lets several browser profiles collaborate on one machine
    // without OIDC. Only a build with the `dev-login` feature reads the name,
    // and no release build turns it on (`ZK-045`, `dev_login.rs`).
    //
    // A return from the identity provider comes first: the page booted on it,
    // and the Sync worker exchanges it for the session (`CHROME-096`). It is
    // read once, and only if this tab started it (`CHROME-101`).
    match signin::take_boot_return() {
        signin::BootReturn::Accepted(ret) => {
            tracing::info!("Provider return for '{}'", ret.provider);
            gate.arrival.set(keys_gate::Arrival::Returning);
            shell_outbox.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::ProviderReturn {
                    provider: ret.provider,
                    code: ret.code,
                    state: ret.state,
                },
            });
        }
        // The panel says that the sign-in did not finish (`CHROME-560`).
        signin::BootReturn::Dropped => gate.arrival.set(keys_gate::Arrival::Unfinished),
        signin::BootReturn::None => {
            if dev_login::sign_in_at_boot(&shell_outbox) == dev_login::BootSignIn::None {
                // No other sign-in: the Sync worker resumes the session this
                // device kept, or answers why it opened none (`SRV-323`).
                // The placeholder stands until it answers (`CHROME-563`).
                shell_outbox.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::ResumeSession,
                });
            }
        }
    }

    // Spawn the Sync worker: a SEPARATE wasm instance in its own Web Worker. Its
    // onmessage decodes `LogicEvent`s into `sync_to_logic_tx` (-> Logic). Kept
    // alive for the whole session by being captured in the relay closure.
    //
    // `sync_start` gates the Logic->Sync relay: the worker installs its inbound
    // onmessage only at the end of its async wasm bootstrap. Any command posted
    // before then is dropped. The relay holds commands (they wait in
    // `logic_to_sync_rx`) until the worker announces itself (`SYNC-057`).
    // Without it the boot `DevLogin`, enqueued above before this spawn, raced
    // the bootstrap and was lost whenever the worker came up slowly.
    let sync_start = Rc::new(RefCell::new(ambre_bus::start::StartGate::new()));
    let sync_worker = spawn_sync_worker(Rc::clone(&sync_inbox), Rc::clone(&sync_start));
    call::install(&sync_worker, &shell_outbox);

    // The canvas document-swap handle is created by `run_with` below (after the
    // chrome mounts the `<canvas>`); the route effect reads it through this slot.
    let switcher_slot: Slot<DocSwitcher> = Rc::new(RefCell::new(None));

    // ---- Mount the Leptos shell (once). Reactive state is created inside the
    // mount owner and pulled back out via slots for the imperative relay below. -
    let store_slot: Slot<CommandStates> = Rc::new(RefCell::new(None));
    let toile_store_slot: Slot<CommandStates> = Rc::new(RefCell::new(None));
    let commands_slot: Slot<shell::CommandPath> = Rc::new(RefCell::new(None));
    let anchor_slot: Slot<RwSignal<Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>>> =
        Rc::new(RefCell::new(None));
    let toasts_slot: Slot<Toasts> = Rc::new(RefCell::new(None));
    let user_slot: Slot<RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>> =
        Rc::new(RefCell::new(None));
    let docs_slot: Slot<RwSignal<Vec<DocItem>>> = Rc::new(RefCell::new(None));
    let members_slot: Slot<RwSignal<Vec<MemberInfo>>> = Rc::new(RefCell::new(None));
    let devmode_slot: Slot<RwSignal<Option<landing::SignInMode>>> = Rc::new(RefCell::new(None));
    let current_doc_slot: Slot<RwSignal<Option<Id<Document>>>> = Rc::new(RefCell::new(None));
    let relays_slot: Slot<shell::Relays> = Rc::new(RefCell::new(None));
    let style_slot: Slot<trame_chrome::StyleState> = Rc::new(RefCell::new(None));
    let chrome_status_slot: Slot<RwSignal<ChromeStatus>> = Rc::new(RefCell::new(None));

    // The Paste-button signal: the shell decodes an async clipboard read and
    // hands the transport to the host, which routes it to the active view
    // (`UI-THREAD-024`). `Send`, so it crosses the Router's Send boundary.
    // Bounded like every link: one paste per gesture, drained each frame.
    let (paste_tx, paste_rx) = conduit::local::<ClipboardPaste>(CHANNEL_CAPACITY);

    mount_shell(shell::ShellWiring {
        to_logic: shell_outbox.clone(),
        clipboard_paste: paste_tx,
        raf: raf.clone(),
        theme_ctl: theme_ctl.clone(),
        account_settings,
        boot_doc,
        booted,
        slots: shell::ShellSlots {
            store: Rc::clone(&store_slot),
            toile_store: Rc::clone(&toile_store_slot),
            anchor: Rc::clone(&anchor_slot),
            toasts: Rc::clone(&toasts_slot),
            user: Rc::clone(&user_slot),
            docs: Rc::clone(&docs_slot),
            members: Rc::clone(&members_slot),
            devmode: Rc::clone(&devmode_slot),
            current_doc: Rc::clone(&current_doc_slot),
            relays: Rc::clone(&relays_slot),
            style: Rc::clone(&style_slot),
            chrome_status: Rc::clone(&chrome_status_slot),
            commands: Rc::clone(&commands_slot),
        },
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
        avatars: avatar_book,
        peers,
        gate,
        home: home_state,
        presenter_slide,
        presenter_notes,
        presenter_frame,
        broadcasting_toile,
        live_start_toile,
        following_toile,
        presenter_peer_toile,
        perf_snap,
        sheets,
        trame: trame_signals,
        toile: toile_signals,
    })
    // The shell stands for the life of the page.
    .forget();
    let commands = commands_slot
        .borrow()
        .clone()
        .expect("command path created during mount");

    let store = store_slot
        .borrow()
        .clone()
        .expect("store created during mount");
    let toile_store = toile_store_slot
        .borrow()
        .clone()
        .expect("Toile store created during mount");
    let anchor_pos = anchor_slot
        .borrow()
        .expect("anchor signal created during mount");
    let toasts = toasts_slot.borrow().expect("Toasts created during mount");
    let username = user_slot
        .borrow()
        .expect("user signal created during mount");
    let docs = docs_slot
        .borrow()
        .expect("docs signal created during mount");
    let members = members_slot
        .borrow()
        .expect("members signal created during mount");
    let dev_mode = devmode_slot
        .borrow()
        .expect("dev_mode signal created during mount");
    let current_doc = current_doc_slot
        .borrow()
        .expect("current_doc signal created during mount");
    // Each application's relay, read back for the switchboard, which hands
    // it every event (`ARCH-018`).
    let (trame_relay, toile_relay, murmure_relay) =
        relays_slot.borrow().expect("relays created during mount");
    // Formatting-toolbar style state (`trame-cell-styles`), read back for the
    // switchboard, which hands it every event.
    let style_state = style_slot
        .borrow()
        .expect("style state created during mount");
    // Chrome status indicator, read back for the switchboard (sets it on
    // `UiEvent::DocumentReady` / `ConnectionStatus`) and the route poll (arms
    // `hydrating` on a document switch).
    let chrome_status = chrome_status_slot
        .borrow()
        .expect("chrome_status signal created during mount");

    // Learn whether the server enables dev login (drives the signed-out panel).
    // Unauthenticated, Main-thread fetch -- a pre-session concern.
    wasm_bindgen_futures::spawn_local(async move {
        dev_mode.set(Some(landing::SignInMode::from_dev_flag(
            fetch_dev_mode().await,
        )));
    });

    // Keyboard: resolve registered chords and dispatch to the routed document.
    let command_canvas = commands.canvas;
    install_command_keys(keymap, commands.clone());

    // The Sync worker seals each row the store keeps and opens it again
    // (`RESID-025`).
    let vault = vault::Vault::new(shell_outbox.clone());
    // The drafts the composer keeps go to the same store
    // (`ambre-spec-murmure-composer.md`).
    let draft_keeper = host::DraftKeeper::new(murmure_relay.drafts(), vault.clone());
    // Local persistence: open the IndexedDB store on this (Main) thread, where
    // the event loop is live. The store is shared with the switchboard below,
    // which saves snapshots Logic emits.
    let kept_inviters = kept::KeptInviters::default();
    let mut persist = persist::PersistLink::open(
        draft_keeper.clone(),
        shell_outbox.clone(),
        kept_inviters.clone(),
        vault.clone(),
        boot_doc_typed,
        logic_to_persist_rx,
        home_state.copies,
    );

    // The single UI-thread dispatcher, pumped once per frame regardless of route.
    // It runs the persist drain, the Logic->Sync relay and the anchor mirror. It
    // also runs the Logic->UI fan-out: command state to the chrome, session/list
    // to the landing, content to the view.
    let mut anchor_mirror = anchor::AnchorMirror::new(anchor_pub.clone(), anchor_pos);
    let perf_pub_pump = perf_pub.clone();
    let filter_open_pump = filter_open_pub.clone();
    let list_open_pump = list_open_pub.clone();
    let busy_pump = busy_pub.clone();
    let notice_pump = notice_pub.clone();
    let persist_store_frame = persist.store();
    let vault_frame = vault.clone();
    // A file that landed waits for the Logic thread as a create does. It turns
    // no control of the creation row busy, so its kind is held apart.
    let lander = creating::Creator {
        to_logic: shell_outbox.clone(),
        toasts,
        pending: RwSignal::new(None),
    };
    let mut busy_notice = switchboard::BusyNotice::default();
    let mut named_roles = switchboard::NamedRoles::default();
    let mut perf_cadence = switchboard::PerfCadence::default();
    // The relay's decisions, and the state they keep across frames.
    let mut decisions = switchboard::Switchboard::new(if boot_is_murmure {
        switchboard::Page::Murmure
    } else {
        switchboard::Page::Document
    });
    let relay_tx = shell_outbox.clone();
    let trash_tx = shell_outbox.clone();
    let departures = shell::Departures::new(home_state, toasts, shell_outbox.clone());
    // The chrome of each document application, fed from each event.
    let chrome_mirror = chrome_mirror::ChromeMirror {
        store,
        toile_store,
        prose_signals,
        style_state,
        toasts,
        trame_panels: trame_relay,
        toile_panels: toile_relay,
    };
    // The Murmure chrome, fed from each event, and its presence refresh.
    let murmure_mirror =
        murmure_mirror::MurmureMirror::new(murmure_relay, shell_outbox.clone(), toasts);
    // The avatar pictures each event asks for or drops (`PROFILE-003`).
    let mut avatar_painter = avatars::AvatarPainter::new(
        avatar_book,
        shell_outbox.clone(),
        if boot_is_murmure {
            avatars::CanvasFaces::Drawn
        } else {
            avatars::CanvasFaces::None
        },
    );
    // An invite link pasted over the page it opens changes the fragment alone,
    // which loads nothing. The page loads again, as from any other page
    // (`SYNC-431`).
    leptos::prelude::window_event_listener(leptos::ev::hashchange, |_| {
        if route::current_inviter().is_some() {
            crate::platform::reload();
        }
    });
    let murmure_reach = murmure_mirror.reach();
    murmure_mirror.ring_here(if boot_is_murmure {
        call_ring::Answers::Here
    } else {
        call_ring::Answers::InNewTab
    });
    if boot_is_murmure {
        murmure_reach.set(murmure_mirror::Reach::Channels);
        murmure_mirror.keep_presence();
        // A space of the home opens Murmure on that space (`CHROME-524`).
        if let Some(space) = route::chosen_space(&route::current()) {
            murmure_relay.space.set(Some(space));
        }
        // A link to a message sits in the fragment (the Murmure message links
        // spec). The page reads it at the boot, and when the fragment changes.
        let read_link = move || {
            if let Some(link) = route::current_message_link() {
                murmure_relay.arriving.set(Some(link));
            }
        };
        read_link();
        leptos::prelude::window_event_listener(leptos::ev::hashchange, move |_| read_link());
    }
    // The home lists the spaces of the user and marks them from the activity
    // answer, as a Murmure page does at its boot. It asks once per page, the
    // first time it shows (`CHROME-524`, `CHROME-541`).
    let mut home_spaces_asked = boot_is_murmure;
    // A page that shows a document asks for the calls alone. It asks once the
    // document shows, so the listing never delays it (the Murmure calls spec, the ring).
    let mut calls_asked = false;
    // The switchboard's handle on the view fan-out: it routes every view's
    // events, and prunes a child sender whose receiver has been dropped.
    let view_fan_out_relay = Rc::clone(&view_fan_out);

    // The SPA route binding, polled each frame: the client URL is the single
    // source of truth for the routed document.
    let mut route_binding = route_binding::RouteBinding::new(
        Rc::clone(&switcher_slot),
        shell_outbox.clone(),
        raf.clone(),
        current_doc,
        chrome_status,
        kept_inviters,
    );
    let mut tab_title = tab_title::TabTitle::new(docs);

    // The outbox a language picked before the session leaves through.
    let pick_outbox = shell_outbox.clone();
    let pre_frame = move || {
        // What the launcher's outbox held on an earlier turn leaves first, so
        // nothing this turn sends overtakes it (`BUS-011`). The relay runs on
        // the hidden page's timer too, so the flush does as well (`CANVAS-075`).
        relay_tx.flush();
        let cur_doc = route_binding.poll();
        if !home_spaces_asked && cur_doc.is_none() && me.get_untracked().is_some() {
            home_spaces_asked = true;
            murmure_reach.set(murmure_mirror::Reach::Channels);
            route_binding.after_kept_pins(
                ambre_murmure::chrome::MurmureRelay::boot()
                    .map(|command| command.map(AppCommand::embed)),
            );
        }
        if !home_spaces_asked
            && !calls_asked
            && cur_doc.is_some()
            && me.get_untracked().is_some()
            && chrome_status.with_untracked(|s| s.hydrating == Hydration::Idle)
        {
            calls_asked = true;
            route_binding.after_kept_pins([LogicCommand::WatchCalls]);
        }

        // Browser tab title, recomputed each frame and written on a change.
        tab_title.show(cur_doc);

        // Persist Logic -> local store, once the store is open.
        persist.drain();

        // A plaintext file the picker read: its payload lands sealed, as every
        // copy does (`RESID-025`).
        if let Some(file) = opened_file.get_untracked() {
            opened_file.set(None);
            platform::open_plaintext_container(
                file.into_payload(),
                lander.clone(),
                vault_frame.clone(),
            );
        }
        // TOFU: a confirmed prompt -> pin the fetched keys in `trusted_keys` and
        // fire phase 2 of the invite (`ambre-spec-key-verification.md`). Handled here
        // rather than in `AppRoot` because the trusted-key store is Main-thread
        // owned (this relay). Writing the pin before dispatch is normative.
        if let Some(p) = tofu_confirm.get_untracked() {
            tofu_confirm.set(None);
            let role = people.with_untracked(people_form_state::State::granted);
            let now = Instant::<Authored>::new(js_sys::Date::now() as u64);
            let local = persist_store_frame.borrow().clone();
            let relay_tx = relay_tx.clone();
            wasm_bindgen_futures::spawn_local(async move {
                tofu::confirm(
                    &p,
                    role,
                    now,
                    async |user, keys| {
                        if let Some(local) = local {
                            local.save_pin(user, keys).await;
                        }
                    },
                    |cmd| {
                        relay_tx.send(cmd);
                    },
                )
                .await;
            });
        }

        // Relay Logic -> Sync: drain commands and postMessage them to the Sync
        // worker (postcard, big payloads transferred zero-copy). `sync_worker` is
        // captured here, which is what keeps the worker alive for the session.
        // Held back until the worker announces itself (`sync_start`): commands
        // stay in `logic_to_sync_rx`, in order, through the worker's bootstrap.
        // Sync -> Logic: re-offer what the channel refused on an earlier turn.
        sync_inbox.borrow_mut().flush();
        relay_pressure(&sync_inbox, &sync_worker);

        sync_start
            .borrow()
            .drain(&logic_to_sync_rx, |cmd| match postcard::to_allocvec(&cmd) {
                Ok(bytes) => post_to_worker(&sync_worker, &ambre_core::Payload::new(bytes)),
                Err(e) => tracing::error!("[UI->Sync] failed to encode SyncCommand: {e}"),
            });

        // Re-offer what a view's queue could not take on an earlier turn
        // (`BUS-038`). Ordered, and ahead of the fresh stream, so a view never
        // sees a later delta before an earlier one. A view that lost an event
        // and reads again has its document resent (`BUS-041`).
        for document_id in view_fan_out_relay.flush() {
            relay_tx.send(LogicCommand::ResendState { document_id });
        }

        // Mark the turn that takes Logic's answers off the channel: the mark
        // splits a keystroke's confirmation between the relay and the view.
        let mut relayed = false;
        // TOFU: classify a fetched key against the pinned one. Trusted (same
        // key) -> its request leaves straight away; new (no pin) or changed
        // (divergence) -> the modal prompt decides. The pin is read off-thread
        // (async IndexedDB) and opened by the Sync worker, under the tag of
        // the contact (`RESID-038`). The store borrow is never held across it.
        let classify_against_pin = |prompt: TofuPrompt| {
            let local = persist_store_frame.borrow().clone();
            let relay = relay_tx.clone();
            let prompt_sig = tofu_prompt;
            wasm_bindgen_futures::spawn_local(async move {
                let pinned = match local {
                    Some(local) => local.load_pin(prompt.user_id).await,
                    None => None,
                };
                let now = Instant::<Authored>::new(js_sys::Date::now() as u64);
                let role = people.with_untracked(people_form_state::State::granted);
                match switchboard::pin_read(prompt, pinned, role, now) {
                    tofu::Next::Proceed(cmd) => {
                        relay.send(cmd);
                    }
                    tofu::Next::Ask(prompt) => prompt_sig.set(Some(prompt)),
                }
            });
        };
        while let Ok(ev) = logic_to_ui_rx.try_recv() {
            if !relayed {
                relayed = true;
                host::mark(ambre_prose::ui::probe::ProbeName::Relay);
            }
            commands.hear_roles(&ev, &mut named_roles);
            // Fan a nested child's stream out to its own view queues, and skip
            // every top-level chrome mirror below. A child's events must not
            // drive the parent's formula bar, zoom chip or status band. Only a
            // document that is a LIVE child is diverted; the top-level document's
            // events (and untagged service events) fall through unchanged.
            let Some(ev) = view_fan_out_relay.divert(ev) else {
                continue;
            };
            // The history of the document of the page, and what a document the
            // canvas does not show would write over what it shows.
            match ev {
                UiEvent::Versions { document_id, event } => {
                    if current_doc.get_untracked() == Some(document_id) {
                        commands.tell_versions(version_history_form_state::Msg::Told(event));
                    }
                    continue;
                }
                UiEvent::Viewport { document_id, .. } if commands.hides(document_id) => continue,
                _ => {}
            }
            // The seal of a local row this thread asked for, which no view
            // awaits (`RESID-025`). The vault takes the event by value, so
            // each opened row moves out of its wrapper with no copy.
            let ev = match ev {
                UiEvent::Rest { id, evt } => match vault_frame.answer(id, evt) {
                    Some(evt) => UiEvent::Rest { id, evt },
                    None => continue,
                },
                ev => ev,
            };
            // The signed-in devices of the settings, which no other view reads.
            match home_state.devices.hear(&ev, &relay_tx) {
                devices::Heard::List => continue,
                devices::Heard::Ended(ask) => {
                    toasts.success(match ask {
                        ambre_bus::SessionAsk::EndOthers => {
                            ambre_chrome::commands::tr!("The other sessions ended")
                        }
                        _ => ambre_chrome::commands::tr!("The session ended"),
                    });
                    continue;
                }
                devices::Heard::Other => {}
            }
            if home_state.deletion.hear(&ev, &relay_tx) {
                continue;
            }
            // So does the question before a departure.
            if departures.hear(&ev) {
                continue;
            }
            // The members dialog tells the failure of its own requests.
            if let Some(msg) = people_form_state::Msg::of(&ev) {
                let told = match (&ev, &msg) {
                    (UiEvent::ApiError { .. }, people_form_state::Msg::Refused { request, .. }) => {
                        people.with_untracked(|s| s.tells(*request))
                    }
                    _ => false,
                };
                people.update(|s| {
                    s.update(msg);
                });
                if told {
                    continue;
                }
            }
            // Each application's chrome, then Murmure's, from this event.
            chrome_mirror.mirror(&ev);
            murmure_mirror.mirror(&ev);
            for face in avatar_painter.paint(&ev) {
                view_fan_out_relay.deliver(face);
            }
            if !avatar_painter.current(&ev) {
                continue;
            }
            // The trash and the copies answer first: a delete names its undo
            // before the list reads again.
            home::hear(home_state, toasts, &trash_tx, &ev);
            // The relay decides what a service event calls for, and this
            // closure applies each decision in order.
            let shown = switchboard::Shown {
                current: current_doc.get_untracked(),
                status: chrome_status.get_untracked(),
                keys: gate.face.get_untracked(),
                account_form: if keys.has_form() {
                    switchboard::AccountForm::Shown
                } else {
                    switchboard::AccountForm::Hidden
                },
            };
            for effect in decisions.service(&ev, shown, &murmure_relay) {
                match effect {
                    switchboard::Effect::Notice(notice) => {
                        toasts.raise(notice.kind, notice.voice, notice.text);
                    }
                    // Under a retention, a failed open may show the card of
                    // an expiry in place of the warning. The document was
                    // listed with a past expiry, or never listed
                    // (`CHROME-486`, `CHROME-487`).
                    switchboard::Effect::OpenFailed {
                        document_id,
                        notice,
                    } => {
                        let now = ambre_core::Instant::<ambre_core::UnixMs>::new(
                            js_sys::Date::now() as u64,
                        );
                        let listed = docs.with_untracked(|list| {
                            list.iter()
                                .find(|d| d.document_id == document_id)
                                .map(|d| d.expires_at)
                        });
                        let expired = match listed {
                            None => true,
                            Some(at) => at.is_some_and(|at| at.get() <= now.get()),
                        };
                        if expired && home_state.limits.with_untracked(|l| l.retention.is_some()) {
                            home_state.gone.set(Some(document_id));
                        } else {
                            toasts.raise(notice.kind, notice.voice, notice.text);
                        }
                    }
                    switchboard::Effect::CapRefused(document_id) => {
                        let owner = docs.with_untracked(|list| {
                            list.iter()
                                .find(|d| d.document_id == document_id)
                                .and_then(|d| d.owner)
                        });
                        let whose = CapHold::of(owner, me.get_untracked());
                        if chrome_status.with_untracked(|s| s.held != CapHold::Clear) {
                            chrome_status.update(|s| s.held = whose);
                        }
                        let cap = home_state.limits.with_untracked(|l| l.cap);
                        toasts.raise(
                            ambre_chrome::ToastKind::Warning,
                            ambre_chrome::ToastVoice::Announced,
                            whose.toast(cap),
                        );
                    }
                    switchboard::Effect::ApplySettings(settings) => {
                        let theme = settings_view::rendered(
                            settings.theme,
                            platform::boot_theme(platform::system_scheme()),
                        );
                        if theme != settings_theme.get() {
                            platform::set_theme(&settings_theme, theme);
                        }
                        home_state
                            .deletion
                            .act(|flow| flow.marked(settings.account_end));
                        account_settings.set(Some(settings.clone()));
                        // Another device, or the picker, moved the language:
                        // every label redraws (`SETTINGS-037`).
                        ambre_chrome::set_language(ambre_chrome::interface_locale(
                            &settings.interface_language,
                            &platform::browser_language(),
                        ));
                        platform::keep_boot_hint(&settings.boot_hint());
                    }
                    switchboard::Effect::Send(command) => {
                        relay_tx.send(command);
                    }
                    // The boot's opens check against the kept pins, so the
                    // pins go first (`SYNC-243`).
                    switchboard::Effect::BootMurmure => route_binding.after_kept_pins(
                        ambre_murmure::chrome::MurmureRelay::boot()
                            .map(|command| command.map(AppCommand::embed)),
                    ),
                    switchboard::Effect::SignedIn {
                        user_id,
                        display_name,
                    } => {
                        username.set(Some(display_name.clone()));
                        me.set(Some(user_id));
                        // The session is ready: the list replaces the gate.
                        gate.open();
                        // A language picked before the session joins its
                        // settings (`CHROME-571`).
                        before_home::join_pick(&pick_outbox);
                        draft_keeper.signed_in(user_id);
                        persist.signed_in(user_id);
                        // The embed choices of this account alone (`ZK-048`).
                        host::embed_account(Some(user_id));
                        // A sign-out in another tab ends this one's session
                        // too (`CHROME-633`).
                        let keeper = draft_keeper.clone();
                        tab_signal::on_exit(move |exit| leave_tab(keeper, exit));
                    }
                    switchboard::Effect::SubscribePush(key) => {
                        let outbox = relay_tx.clone();
                        crate::push::subscribe(
                            key.clone(),
                            Rc::new(move |command| {
                                outbox.send(command);
                            }),
                        );
                    }
                    switchboard::Effect::LeaveSession(exit) => {
                        crate::push::forget();
                        tab_signal::announce_exit(exit);
                        leave_tab(draft_keeper.clone(), exit);
                    }
                    switchboard::Effect::AskKeys(face) => {
                        gate.refusal.set(None);
                        gate.face.set(Some(face));
                    }
                    switchboard::Effect::Identify {
                        display_name,
                        email,
                    } => gate.identify(display_name.clone(), email.clone()),
                    switchboard::Effect::RefuseSeal(weakness) => commands.refuse_seal(weakness),
                    switchboard::Effect::Arrive(arrived) => {
                        let exit = signin::take_exit();
                        // The page that left held its store open, which this
                        // one does not: the delete ends here.
                        if exit == Some(keys_gate::Exit::AccountDeleted) {
                            wasm_bindgen_futures::spawn_local(crate::persist::finish_erase());
                        }
                        gate.arrival.set(arrived.after(exit));
                    }
                    switchboard::Effect::SignInRefused(cause) => {
                        gate.arrival
                            .update(|arrival| *arrival = arrival.refused(cause));
                    }
                    switchboard::Effect::RefuseKeys(cause) => {
                        gate.refusal
                            .set(Some(keys_gate::GateRefusal::Worker(cause)));
                    }
                    switchboard::Effect::FollowProvider { url, state } => {
                        signin::follow_address(url, state, |url| {
                            if let Some(window) = web_sys::window() {
                                let _ = window.location().set_href(url.as_str());
                            }
                        });
                    }
                    switchboard::Effect::ShowDocuments(documents, limits) => {
                        home_state.limits.set(limits);
                        docs.set(
                            documents
                                .iter()
                                .map(|d| DocItem {
                                    document_id: d.document_id,
                                    doc_type: d.doc_type,
                                    name: d.name.clone(),
                                    updated_at: d.updated_at,
                                    member_count: d.member_count,
                                    role: d.role,
                                    owner: d.owner,
                                    expires_at: d.expires_at,
                                })
                                .collect(),
                        );
                        home_state.listed.set(home::Listing::Arrived);
                    }
                    // A home with no list yet shows the failure in its place;
                    // a list that arrived stays (`CHROME-587`).
                    switchboard::Effect::ListFailed(failure) => {
                        home_state
                            .listed
                            .update(|listed| *listed = listed.failed(failure));
                    }
                    switchboard::Effect::DropDocument(document_id) => {
                        docs.update(|list| list.retain(|d| d.document_id != document_id));
                    }
                    switchboard::Effect::GoHome => {
                        if let Some(window) = web_sys::window() {
                            let _ = window.location().set_href("/");
                        }
                    }
                    switchboard::Effect::OpenCreated {
                        doc_type,
                        document_id,
                    } => {
                        creating::created(doc_type, document_id);
                        route_binding.expect_new(doc_type, document_id);
                    }
                    switchboard::Effect::ForgetCreate => creating::failed(),
                    switchboard::Effect::ShowMembers(list) => {
                        members.set(list.to_vec());
                        // A member list names the owner the home asked for
                        // (`CHROME-538`).
                        home_state.owners.update(|owners| owners.learn(list));
                    }
                    // The share dialog shows the link and copies it on a
                    // click, never here: a browser refuses a write outside a
                    // gesture (`SYNC-245`).
                    switchboard::Effect::ShowInviteLink {
                        document_id,
                        inviter,
                    } => invite_link.set(Some(shell::InviteLink {
                        document_id,
                        inviter,
                    })),
                    switchboard::Effect::Classify(prompt) => classify_against_pin(prompt),
                    switchboard::Effect::Status(status) => chrome_status.set(status),
                    switchboard::Effect::RelayLink(link) => home_state.relay.set(Some(link)),
                    switchboard::Effect::ShowPeers { document_id, users } => {
                        peers.set(Some(shell::DocPeers {
                            document_id,
                            users: users.to_vec(),
                        }));
                    }
                    switchboard::Effect::ShowWords(words) => keys.show_words(words.clone()),
                    switchboard::Effect::Refused(cause) => keys.refuse(cause),
                    switchboard::Effect::CloseKeys => keys.close(),
                    switchboard::Effect::Offer(offer) => crate::account::fill_offer(offer),
                    switchboard::Effect::AddressReclaimed => keys.address_reclaimed(),
                }
            }
            match switchboard::destination(ev) {
                // Version recovery, the type check and the local store are the
                // same steps a plaintext file walks.
                switchboard::Destination::OpenFile(container) => {
                    platform::open_plaintext_container(
                        container,
                        lander.clone(),
                        vault_frame.clone(),
                    );
                }
                // Content (and everything else) still flows to the view
                // unchanged.
                switchboard::Destination::View(ev) => view_fan_out_relay.deliver(ev),
            }
        }

        anchor_mirror.step();

        // Say that the view stopped taking input, and say when it resumes
        // (`BUS-016`). The view restates the level every frame, so this reads the
        // edge: one notice per episode rather than one per frame. Without it the
        // user meets a document answering nothing and reads it as a freeze.
        // The launcher's outbox counts as well: a held route change or menu
        // command is a document catching up, as a held edit is.
        let load = if busy_pump.is_busy() || relay_tx.is_busy() {
            switchboard::Load::Behind
        } else {
            switchboard::Load::Current
        };
        if let Some(notice) = busy_notice.step(load) {
            toasts.raise(notice.kind, notice.voice, notice.text);
        }

        // A launcher command past the outbox's bound did not leave. Say so,
        // since the user meets a click that did nothing (`BUS-018`).
        if relay_tx.take_refusal() {
            toasts.error(ambre_chrome::commands::tr!(
                "The document is busy, and an action did not go through. Try it again."
            ));
        }

        // A write of a reader did not leave, and nothing was drawn. One
        // notice stands however many letters they type (`BUS-050`).
        if relay_tx.take_read_only_attempt() {
            commands.say_read_only();
        }

        // Raise what the view could not show on the board.
        for message in notice_pump.take() {
            // A key held down repeats: one toast stands for all of them.
            toasts.raise_once(ambre_chrome::ToastKind::Warning, message);
        }

        // Open the shared filter popover when the canvas raised the one-shot intent
        // (`trame-shared-filter`): a click on an in-canvas autofilter button. The
        // view already moved the active cell onto the button's column, so the anchor
        // mirrored just above points at it. It asked nothing else. This runs the
        // exact body of the context-menu `FILTER_COLUMN` branch, so the two entry
        // points share one filter code path.
        if filter_open_pump.take()
            && let Some(trame) = commands.handler.trame()
        {
            commands.send(trame.open_filter());
        }

        // Open the values of a list cell when the canvas raised the intent: a
        // press of its arrow, or Alt+Down (`trame-cell-editing`).
        if let Some(at) = list_open_pump.take()
            && let Some(trame) = commands.handler.trame()
        {
            commands.send(trame.open_cell_list(at));
        }

        // Mirror the view's perf snapshot into the status-bar signal, at the
        // cadence the switchboard decides on the page clock.
        let now = web_sys::window()
            .and_then(|w| w.performance())
            .map_or(Instant::<PageLoad>::EPOCH, |p| {
                Instant::<PageLoad>::new(p.now())
            });
        if let Some(snapshot) = perf_cadence.step(now, &perf_pub_pump) {
            perf_snap.set(snapshot);
        }
    };

    // Boot the canvas (once). It grabs the `<canvas>` the chrome just mounted,
    // and drives the Trame view through the rAF loop. It returns the
    // document-swap handle the route effect uses on navigation.
    let view_tx_logic = shell_outbox.clone();

    // Child-view factory for nested `doc_embed`s. `FrameHost` cannot build an
    // `AppView` (it is app-agnostic, and the chrome signals need a reactive owner
    // it does not have), so the launcher supplies this. Each call registers a
    // demultiplexed Logic->UI queue and returns a view in embedded mode (it does
    // not grab the text pipe). The chrome signals below are throwaway: no DOM
    // reads them, so every child shares one dead set. It is created here, in the
    // launcher's leptos owner, where `RwSignal::new` is valid.
    let child_to_logic = shell_outbox.clone();
    let view_fan_out_factory = Rc::clone(&view_fan_out);
    let child_theme_ctl = theme_ctl.clone();
    // An embedded child sends on its host board's UI->Logic queue, so the two
    // share one busy level rather than each holding a level nobody reads.
    let child_busy_pub = busy_pub.clone();
    let child_notice_pub = notice_pub.clone();
    let paste_notice_pub = notice_pub.clone();
    let ch_toile_ctx_scope = RwSignal::new(ambre_toile::ui::menu::CtxScope::default());
    let ch_toile_menu_cmd = RwSignal::new(None::<StaticKey<Commands>>);
    let ch_toile_active_tool = RwSignal::new(ambre_toile::ui::Tool::default());
    let ch_toile_cursor = RwSignal::new(None::<ambre_toile::ui::palette::CanvasCursor>);
    let ch_toile_zoom = RwSignal::new(Scale::<Board, View>::ONE);
    let ch_toile_sel_stats = RwSignal::new(None::<toile_chrome::SelStats>);
    let ch_toile_style_model = RwSignal::new(None::<toile_chrome::StyleModel>);
    let ch_toile_float_bar = RwSignal::new(None::<toile_chrome::FloatBar>);
    let ch_toile_comments = toile_chrome::CommentSignals {
        panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        list: RwSignal::new(Vec::new()),
        open: RwSignal::new(None),
        draft: RwSignal::new(None),
        intent: RwSignal::new(None),
    };
    let ch_toile_deck = toile_chrome::DeckSignals {
        panel: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        view: RwSignal::new(Default::default()),
        intent: RwSignal::new(None),
        show_bar: RwSignal::new(Default::default()),
        show_intent: RwSignal::new(None),
        motion: RwSignal::new(Default::default()),
        presenter_view: RwSignal::new(ambre_toile::ui::PanelState::Closed),
        notes: RwSignal::new(None),
        pictures: RwSignal::new(Default::default()),
    };
    let ch_toile_dropped_file = RwSignal::new(None::<toile_chrome::DroppedFile>);
    let ch_toile_placed_embed = RwSignal::new(None::<toile_chrome::PlacedEmbed>);
    let ch_toile_set_link = RwSignal::new(None::<toile_chrome::LinkEdit>);
    let ch_toile_followed_link = RwSignal::new(None::<toile_chrome::ShellNav>);
    let ch_formula_ref = RwSignal::new(String::new());
    let ch_formula_text = RwSignal::new(String::new());
    let ch_formula_action = RwSignal::new(None::<FormulaAction>);
    let ch_tr_sel_stats = RwSignal::new(None::<trame_chrome::SelStats>);
    let ch_tr_ctx_scope = RwSignal::new(trame_chrome::MenuScope::default());
    let ch_tr_zoom = RwSignal::new(Scale::<Doc, View>::ONE);
    let ch_tr_active_sheet = RwSignal::new(Id::<Sheet>::from_text(String::new()));
    let ch_tr_filter_active = RwSignal::new(trame_chrome::SheetFilter::Unfiltered);
    let ch_tr_find = trame_chrome::find_port();
    let ch_toile_present = RwSignal::new(PresentMode::Editing);
    let ch_toile_find = toile_chrome::BoardFind::new();
    let make_child_fn = move |document_id: Id<Document>,
                              doc_type: ambre_bus::DocType,
                              size: ambre_draw::Size,
                              text_input: ambre_canvas::TextInput|
          -> AppView {
        // Demultiplexed Logic->UI queue for this child (registered for the relay
        // fan-out; dropped with the child when its embed leaves the cull set).
        let (child_tx, child_rx) = conduit::local::<UiEvent>(CHANNEL_CAPACITY);
        view_fan_out_factory.register(document_id, child_tx);
        match doc_type {
            ambre_bus::DocType::Toile => AppView::Toile(ToileView::new(
                document_id,
                ambre_core::Size::new(
                    ambre_core::Px::<ambre_core::Surface>::new(size.width),
                    ambre_core::Px::<ambre_core::Surface>::new(size.height),
                ),
                ambre_toile::ui::ToileWiring {
                    to_logic: child_to_logic.port(),
                    from_logic: ambre_bus::Feed::embedded(child_rx),
                    text_input,
                    embedding: ambre_canvas::Embedding::Embedded,
                    perf_pub: ambre_canvas::PerfPublisher::new(),
                    busy_pub: child_busy_pub.clone(),
                    notices: child_notice_pub.clone(),
                    theme_ctl: child_theme_ctl.clone(),
                    signals: ambre_toile::ui::ToileSignals {
                        ctx_scope: ch_toile_ctx_scope,
                        menu_cmd: ch_toile_menu_cmd,
                        active_tool: ch_toile_active_tool,
                        cursor: ch_toile_cursor,
                        zoom: ch_toile_zoom,
                        board: RwSignal::new(ambre_toile::ui::grid::BoardLook::default()),
                        sel_stats: ch_toile_sel_stats,
                        style_model: ch_toile_style_model,
                        panel_edits: RwSignal::new(Vec::new()),
                        float_bar: ch_toile_float_bar,
                        comments: ch_toile_comments,
                        deck: ch_toile_deck,
                        dropped_file: ch_toile_dropped_file,
                        placed_embed: ch_toile_placed_embed,
                        set_link: ch_toile_set_link,
                        followed_link: ch_toile_followed_link,
                        present_mode: ch_toile_present,
                        find: ch_toile_find,
                        // An embedded board shows no palette or bar of its
                        // own, so nothing covers it.
                        cover: RwSignal::new(ambre_client_core::cover::Cover::default()),
                    },
                },
            )),
            // Trame, or any non-Toile embed (only Trame/Toile are paintable views;
            // a stray type falls back to Trame rather than crash the frame).
            _ => AppView::Trame(TrameView::new(
                document_id,
                ambre_core::Size::new(
                    ambre_core::Px::<ambre_core::Surface>::new(size.width),
                    ambre_core::Px::<ambre_core::Surface>::new(size.height),
                ),
                ambre_trame::ui::TrameWiring {
                    to_logic: child_to_logic.port(),
                    from_logic: ambre_bus::Feed::embedded(child_rx),
                    text_input,
                    embedding: ambre_canvas::Embedding::Embedded,
                    anchor: ambre_canvas::AnchorPublisher::new(),
                    perf_pub: ambre_canvas::PerfPublisher::new(),
                    busy_pub: child_busy_pub.clone(),
                    filter_open: ambre_canvas::FilterOpenPublisher::new(),
                    list_open: ambre_canvas::ListOpenPublisher::new(),
                    theme_ctl: child_theme_ctl.clone(),
                    clock: Box::new(host::PageClock),
                    signals: ambre_trame::ui::TrameSignals {
                        formula_ref: ch_formula_ref,
                        selection_ref: RwSignal::new(
                            ambre_trame::ui::panel::PanelSelection::default(),
                        ),
                        range_bar: RwSignal::new(None),
                        object: RwSignal::new(None),
                        sheet_setup: RwSignal::new(None),
                        formula_text: ch_formula_text,
                        formula_action: ch_formula_action,
                        live_edit: RwSignal::new(ambre_trame::ui::completion::LiveEdit::Closed),
                        sel_stats: ch_tr_sel_stats,
                        ctx_scope: ch_tr_ctx_scope,
                        zoom: ch_tr_zoom,
                        look: RwSignal::new(ambre_trame::ui::grid::GridLook::default()),
                        active_sheet: ch_tr_active_sheet,
                        filter_active: ch_tr_filter_active,
                        place: RwSignal::new(ambre_trame::ui::why_off::Place::default()),
                        find: ch_tr_find,
                        view_cmd: RwSignal::new(None),
                        dropped: RwSignal::new(None),
                        cover: RwSignal::new(ambre_client_core::cover::Cover::default()),
                        followed: trame_followed,
                    },
                },
            )),
        }
    };

    let switcher = host::run_with(
        ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT,
        move |size: ambre_core::Size<ambre_core::Px<ambre_core::CanvasCss>>, text_input| {
            let w = size.width.surface_length();
            let h = size.height.surface_length();
            // Pick the view by the booted document's type. Cross-type in-session
            // navigation is out of Phase 0: the `DocSwitcher` only swaps the id
            // within one `AppView`, so a Trame<->Toile hop reloads via the route.
            if boot_is_murmure {
                text_input.name_content(ambre_canvas::ContentKind::Conversation);
                let view = host::MurmureView::new(
                    Some(ambre_bus::Feed::embedded(view_rx)),
                    Some(view_tx_logic.port()),
                    busy_pub.clone(),
                    host::page_reads(
                        murmure_relay,
                        text_input,
                        Rc::new(move |text: &str| toasts.warning(text.to_owned())),
                    ),
                    size,
                    theme_ctl,
                );
                #[cfg(feature = "dev-login")]
                crate::held_rows::install(view.outline());
                AppView::Murmure(view)
            } else if booted == ambre_bus::DocType::Prose {
                AppView::Prose(host::ProseView::new(
                    initial_doc,
                    size,
                    host::ProseWiring {
                        to_logic: view_tx_logic.port(),
                        from_logic: ambre_bus::Feed::embedded(view_rx),
                        text_input,
                        theme_ctl,
                        figures: prose_figures,
                        zoom: prose_zoom,
                        annotations: prose_signals,
                        busy_pub: busy_pub.clone(),
                        notices: notice_pub.clone(),
                    },
                ))
            } else if booted == ambre_bus::DocType::Toile {
                AppView::Toile(ToileView::new(
                    initial_doc,
                    ambre_core::Size::new(w, h),
                    ambre_toile::ui::ToileWiring {
                        to_logic: view_tx_logic.port(),
                        from_logic: ambre_bus::Feed::embedded(view_rx),
                        text_input,
                        embedding: ambre_canvas::Embedding::Standalone,
                        perf_pub,
                        busy_pub,
                        notices: notice_pub,
                        theme_ctl,
                        signals: toile_signals,
                    },
                ))
            } else {
                AppView::Trame(TrameView::new(
                    initial_doc,
                    ambre_core::Size::new(w, h),
                    ambre_trame::ui::TrameWiring {
                        to_logic: view_tx_logic.port(),
                        from_logic: ambre_bus::Feed::embedded(view_rx),
                        text_input,
                        embedding: ambre_canvas::Embedding::Standalone,
                        anchor: anchor_pub,
                        perf_pub,
                        busy_pub,
                        filter_open: filter_open_pub,
                        list_open: list_open_pub,
                        theme_ctl,
                        clock: Box::new(host::PageClock),
                        signals: trame_signals,
                    },
                ))
            }
        },
        make_child_fn,
        pre_frame,
        raf,
        host::PasteWiring {
            from_button: paste_rx,
            notices: paste_notice_pub,
            files: Rc::new(move |region, files| {
                platform::hand_files(murmure_relay, region, files);
            }),
        },
        // A lazily fetched script face reaches the Logic thread through the
        // launcher's outbox, the way a base face does at boot (`CANVAS-068`).
        shell_outbox.clone(),
    );
    // Publish the canvas swap handle for the per-frame route poll. The poll
    // reruns every frame, so it binds the routed document as soon as this lands.
    command_canvas.set_value(Some(switcher.clone()));
    *switcher_slot.borrow_mut() = Some(switcher);
}

/// Leaves the session of this tab: the boot hint goes, and once the drafts
/// are written the page boots home afresh (`CHROME-108`). Nothing of the
/// account stays in the clear on the device (`SETTINGS-039`).
fn leave_tab(keeper: host::DraftKeeper, exit: keys_gate::Exit) {
    platform::forget_boot_hint();
    wasm_bindgen_futures::spawn_local(async move {
        keeper.written().await;
        // No later sign-in could open the copies of a deleted account
        // (`CHROME-683`).
        if exit == keys_gate::Exit::AccountDeleted {
            crate::persist::erase_last_store().await;
        }
        signin::leave_session(exit, || {
            if let Some(window) = web_sys::window() {
                let _ = window.location().replace("/");
            }
        });
    });
}
