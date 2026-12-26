//! The wiring of a board view, its chrome signals and its constructor.

use super::*;

/// The chrome signals a board view shares with the shell. The shell reads
/// what the view publishes and writes back what the user asks for. ambre-app
/// creates each signal once and hands the same set to the shell and the view.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct ToileSignals {
    /// The selection scope of a right-click, read by the context menu.
    pub ctx_scope: RwSignal<super::menu::CtxScope>,
    /// The command the context menu chose, for the view to resolve.
    pub menu_cmd: RwSignal<Option<StaticKey<Commands>>>,
    /// The active tool.
    pub active_tool: RwSignal<Tool>,
    /// The position-dependent cursor, `None` for the base cursor of the tool.
    pub cursor: RwSignal<Option<super::palette::CanvasCursor>>,
    /// The board zoom of the camera.
    pub zoom: RwSignal<ambre_core::Scale<ambre_core::Board, ambre_core::View>>,
    /// The look of the board for the panel and the status bar, and the
    /// write of the board section (`TOILE-UI-429`).
    pub board: RwSignal<super::grid::BoardLook>,
    /// The aggregates of the selection.
    pub sel_stats: RwSignal<Option<super::status::SelStats>>,
    /// The common style of the selection, read by the inspector.
    pub style_model: RwSignal<Option<super::style::StyleModel>>,
    /// A whole-style edit from the inspector.
    pub restyle: RwSignal<Option<crate::message::ElementStyle>>,
    /// A write of the position section (`CHROME-248`).
    pub place: RwSignal<Option<super::panel::PlaceEdit>>,
    /// The placement of the floating selection toolbar.
    pub float_bar: RwSignal<Option<super::floatbar::FloatBar>>,
    /// A single-field style edit from the floating toolbar.
    pub quick_style: RwSignal<Option<super::floatbar::StyleEdit>>,
    /// The comments panel and the drop composer.
    pub comments: super::comments::CommentSignals,
    /// The deck panel.
    pub deck: super::deck::DeckSignals,
    /// A file the shell read, for the view to land where it was dropped.
    pub dropped_file: RwSignal<Option<super::interop::DroppedFile>>,
    /// An embed the shell placed, for the view to land on the board.
    pub placed_embed: RwSignal<Option<super::embed::PlacedEmbed>>,
    /// The answer of the link chooser.
    pub set_link: RwSignal<Option<super::link::LinkEdit>>,
    /// A followed link the board cannot perform, for the shell.
    pub followed_link: RwSignal<Option<super::link::ShellNav>>,
    /// The presentation mode the view publishes.
    pub present_mode: RwSignal<crate::message::PresentMode>,
    /// The find counters.
    pub find_result: RwSignal<Option<crate::message::FindResults>>,
    /// What the shell's floating surfaces cover, as each one measures
    /// itself. The view reads it when a fit lands (`ZOOM-011`).
    pub cover: RwSignal<ambre_client_core::cover::Cover>,
}

/// The wiring of a board view: its channels to the Logic thread, its text
/// pipe, its publishers and its chrome signals. ambre-app builds the parts
/// and fills one per view.
pub struct ToileWiring {
    /// The queue to the Logic thread. The view moves it into its outbox,
    /// its one way to write (`BUS-011`).
    pub to_logic: Port<ToileCommand>,
    /// The queue from the Logic thread.
    pub from_logic: Feed<ToileEvent>,
    /// The shared text pipe.
    pub text_input: TextInput,
    /// When embedded as a `doc_embed` child (`toile-embeds`), the child view
    /// must not grab the shared text pipe on construction. The top-level
    /// document owns the caret until the user clicks into the embed. A
    /// top-level view passes `Standalone` and focuses immediately.
    pub embedding: ambre_canvas::Embedding,
    /// The per-frame perf snapshot.
    pub perf_pub: PerfPublisher,
    /// The level a full outbox raises.
    pub busy_pub: BusyPublisher,
    /// What the board must tell the user and cannot show on the board.
    pub notices: NoticePublisher,
    /// The active theme.
    pub theme_ctl: ThemeControl,
    /// The chrome signals the view shares with the shell.
    #[cfg(target_arch = "wasm32")]
    pub signals: ToileSignals,
}

impl ToileView {
    /// A view of `document_id` on a canvas of `canvas`, wired by `wiring`.
    pub fn new(
        document_id: Id<Document>,
        canvas: ambre_core::Size<ambre_core::Px<ambre_core::Surface>>,
        wiring: ToileWiring,
    ) -> Self {
        let ToileWiring {
            to_logic,
            from_logic,
            text_input,
            embedding,
            perf_pub,
            busy_pub,
            notices,
            theme_ctl,
            #[cfg(target_arch = "wasm32")]
            signals,
        } = wiring;
        #[cfg(target_arch = "wasm32")]
        let ToileSignals {
            ctx_scope,
            menu_cmd,
            active_tool,
            cursor,
            zoom,
            board,
            sel_stats,
            style_model,
            restyle,
            place,
            float_bar,
            quick_style,
            comments,
            deck,
            dropped_file,
            placed_embed,
            set_link,
            followed_link,
            present_mode,
            find_result,
            cover,
        } = signals;
        let (canvas_width, canvas_height) = (canvas.width, canvas.height);
        let embedded = embedding == ambre_canvas::Embedding::Embedded;
        if !embedded {
            text_input.name_content(ambre_canvas::ContentKind::Board);
            text_input.focus();
            // No editor is open yet, so a bare key arms a tool (`TOILE-UI-393`).
            text_input.set_typing(ambre_canvas::Typing::Commands);
        }
        let theme = theme_ctl.get();
        let mut view = Self {
            document_id,
            outbox: Outbox::new(to_logic),
            busy_pub,
            notices,
            from_logic,
            cam: ViewportTransform::opening(ambre_draw::Size::new(
                canvas_width.get(),
                canvas_height.get(),
            )),
            display: DisplayViewport {
                version: ambre_core::Seq::ZERO,
                grid_unit: super::grid::BASE_GRID,
                ground: crate::message::BoardGround::Theme,
                reactions: Default::default(),
                pins: Vec::new(),
                slides: Default::default(),
                viewport: Viewport::default(),
                nodes: Vec::new(),
            },
            machine: ToolMachine::new(),
            selection: Vec::new(),
            selection_data: Vec::new(),
            selection_framed: Vec::new(),
            select_all_pending: false,
            arrows: Vec::new(),
            arrow_drag: None,
            group_scope: None,
            preview: None,
            find_hits: Vec::new(),
            find_focus: None,
            pending_find_focus: None,
            editor: None,
            edit_written: None,
            edit_caption_box: Cell::new(None),
            edit_drop: Cell::new(Px::ZERO),
            edit_frame: None,
            edit_pending_open: None,
            edit_open_on_create: None,
            edit_typed: Vec::new(),
            next_create_token: ambre_bus::Token::FIRST,
            just_pasted: Default::default(),
            next_paste_token: ambre_bus::Token::FIRST,
            edit_closing: false,
            caret_drawn: None,
            edit_dirty: false,
            edit_pointer_down: false,
            click_edit_candidate: None,
            copied_over: None,
            last_pointer: Point::new(canvas_width.get() / 2.0, canvas_height.get() / 2.0),
            panning: None,
            kinetic: Default::default(),
            finger: None,
            edge: ambre_draw::kinetic::EdgeScroll::default(),
            space_down: false,
            pointer_mode: PointerMode::default(),
            grid: super::grid::GridShown::Shown,
            snap: super::grid::SnapToGrid::Off,
            detected_mouse: false,
            text_input,
            embedded,
            perf_pub,
            theme_ctl,
            theme,
            needs_full: true,
            overlay_dirty: false,
            viewport_changed: false,
            data_dirty: false,
            pending_viewport: None,
            accepted_version: ambre_core::Seq::ZERO,
            initial_viewport_sent: false,
            fatal: false,
            copies: ambre_bus::KeptCopy::default(),
            #[cfg(target_arch = "wasm32")]
            ctx_scope,
            #[cfg(target_arch = "wasm32")]
            menu_cmd,
            #[cfg(target_arch = "wasm32")]
            active_tool,
            #[cfg(target_arch = "wasm32")]
            cursor,
            #[cfg(target_arch = "wasm32")]
            zoom,
            #[cfg(target_arch = "wasm32")]
            board,
            #[cfg(target_arch = "wasm32")]
            zoom_published: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::ONE,
            #[cfg(target_arch = "wasm32")]
            sel_stats,
            #[cfg(target_arch = "wasm32")]
            style_model,
            #[cfg(target_arch = "wasm32")]
            restyle,
            #[cfg(target_arch = "wasm32")]
            place,
            #[cfg(target_arch = "wasm32")]
            float_bar,
            #[cfg(target_arch = "wasm32")]
            quick_style,
            #[cfg(target_arch = "wasm32")]
            comments,
            #[cfg(target_arch = "wasm32")]
            deck: Box::new(deck),
            #[cfg(target_arch = "wasm32")]
            dropped_file,
            #[cfg(target_arch = "wasm32")]
            placed_embed,
            #[cfg(target_arch = "wasm32")]
            set_link,
            #[cfg(target_arch = "wasm32")]
            followed_link,
            #[cfg(target_arch = "wasm32")]
            present_mode,
            #[cfg(target_arch = "wasm32")]
            find_result,
            #[cfg(target_arch = "wasm32")]
            cover,
            pending_comment_focus: None,
            pending_fit: false,
            last_stats_sel: Vec::new(),
            watched_notes: None,
            pictured: Vec::new(),
            picture_clock: crate::ui::deck::PictureClock::default(),
            selection_stale: false,
            board_count_stale: false,
            comment_list: super::state::CommentList::Fresh,
            announce_next_data: false,
            presence: PeerCursors::default(),
            presence_out: PresenceSender::default(),
            present: PresentMode::Editing,
            transition: None,
            show: crate::ui::show::ShowState::default(),
            show_at: crate::message::SlidePosition::default(),
            show_geo: Box::default(),
            motion: crate::ui::show::Motion::Full,
            #[cfg(not(target_arch = "wasm32"))]
            presenter_view_asked: crate::ui::PanelState::Closed,
            #[cfg(all(test, not(target_arch = "wasm32")))]
            host: Default::default(),
            anim_overrides: HashMap::default(),
            gesture_overrides: HashMap::default(),
            gesture_commit_pending: false,
            landing: None,
            replay: std::collections::VecDeque::new(),
            images: HashMap::default(),
            media_requested: HashSet::default(),
            media_retry: false,
            sharp: crate::ui::sharp::SharpPictures::default(),
            embed_focus: embed::EmbedFocus::default(),
            embed_sessions: embed::EmbedSessions::default(),
            child_route: None,
            frame_now: Instant::<PageLoad>::new(0.0),
        };
        view.request_opening_fit();
        // The pictures of the slides follow the theme the page opens in.
        view.show_picture_theme();
        view
    }

    /// Ask the Logic thread for the bounds of the whole board, so the camera
    /// fits the content once the answer lands (`TOILE-UI-431`). An empty board
    /// answers no bounds and keeps the opening camera, 75 % near the corner.
    fn request_opening_fit(&mut self) {
        self.pending_fit = self.send_edit(ToileCommand::RequestSelectionStats {
            ids: Vec::new(),
            kind: StatsRequestKind::Fit,
        });
    }
}
