//! The fields of `ToileView`: the camera, the selection, the tool, the last
//! display list and the queues to the Logic thread.

use super::*;

ambre_core::define_flag! {
    /// Whether the open comments panel shows the threads as they stand.
    pub(super) enum CommentList {
        /// No thread changed since the panel last asked for them.
        Fresh,
        /// A thread changed, and the panel owes a read.
        Stale,
    }
}

#[cfg(any(test, target_arch = "wasm32"))]
ambre_core::define_flag! {
    /// How much of the data of the selection the view holds (`TOILE-UI-603`).
    pub(super) enum SelectionHeld {
        /// The data of an element is still on its way.
        Part,
        /// Each selected element has its data, or nothing is selected.
        Whole,
    }
}

/// A drag of one end of an arrow, which writes on its release
/// (`toile-connectors`).
pub(super) struct ReAim {
    pub(super) id: Id<Connector>,
    /// The end the pointer holds.
    pub(super) end: End,
    /// The end that stays.
    pub(super) held: crate::logic::connector::Leaving,
    /// The kind of its line, which the preview draws.
    pub(super) kind: crate::message::PathType,
}

pub struct ToileView {
    pub(super) document_id: Id<Document>,
    pub(super) from_logic: Feed<ToileEvent>,
    /// The one send path to the Logic thread. It keeps a lossless command a
    /// full queue could not take, and offers it again on a later frame
    /// (`BUS-011`). It drops a lossy one (`BUS-023`).
    pub(super) outbox: Outbox<ToileCommand>,
    /// The busy level the chrome reads while the outbox holds anything
    /// (`BUS-016`).
    pub(super) busy_pub: BusyPublisher,
    /// What the shell shows the user when the board cannot show it, such as
    /// an edit lost with its element (`TOILE-UI-387`).
    pub(super) notices: NoticePublisher,

    /// The render-thread camera (world <-> screen), updated locally on pan/zoom.
    pub(super) cam: ViewportTransform,
    /// The last culled frame received from Logic (what to paint).
    pub(super) display: DisplayViewport,

    /// Active tool + the gesture state machine (Select + creation tools).
    pub(super) machine: ToolMachine,
    /// Local selection (never persisted; a peer's selection is presence,
    /// `toile-selection`).
    pub(super) selection: Vec<Id<Element>>,
    /// Full display data of the current selection, off-screen included, fetched
    /// from Logic via `RequestSelectionData` (`TOILE-UI-070`, `TOILE-UI-134`).
    /// The culled [`display`](Self::display) omits the selection past the edge,
    /// so the menu scope, the style surfaces and the inline editor read this.
    pub(super) selection_data: Vec<DisplayElement>,
    /// The selected ids a frame holds, from the same reply. The menu offers
    /// removal from a frame by this, whatever the boxes (`TOILE-UI-384`).
    pub(super) selection_framed: Vec<Id<Element>>,
    /// What the user put on every selected element, from the same reply
    /// (`TOILE-UI-563`).
    pub(super) selection_own: crate::message::OwnReactions,
    /// The texts the selected groups hold (`TOILE-UI-589`).
    pub(super) selection_texts: Vec<DisplayElement>,
    /// A select-all waits for Logic's answer to `RequestBoardIds`, which names
    /// every element on the board, off-screen included (`TOILE-UI-033`). The
    /// list is asked for at each select-all: one read at the open would miss
    /// every element created since.
    pub(super) select_all_pending: bool,
    /// The selected arrows (`toile-connectors`), beside
    /// [`selection`](Self::selection). An arrow has no box, so it takes part in
    /// a delete, a style and the paint order, never in a group or a transform.
    pub(super) arrows: Vec<Id<Connector>>,
    /// The end of an arrow the pointer drags.
    pub(super) arrow_drag: Option<ReAim>,
    /// The arrow just drawn is selected once the board names it, unless a
    /// press came between (`TOILE-UI-558`).
    pub(super) select_new_arrow: bool,
    /// Entered group scope (`toile-groups` / `toile-selection`):
    /// while `Some(g)`, a click selects a member inside `g` rather than the whole
    /// group. Entered by double-clicking a grouped element (peels one nesting level
    /// per double-click), left by `Escape` or a document swap. Pure-UI state, never
    /// synced.
    pub(super) group_scope: Option<Id<Element>>,
    /// Live gesture preview (marquee / rubber-band / pen / stroke), world space.
    pub(super) preview: Option<Preview>,

    /// Find-on-board highlight state (`toile-find`), driven by
    /// `FindResults` from Logic. `find_hits` are all matching ids (only those in
    /// the culled set get an outline); `find_focus` is the current match. Local
    /// view state, never synced and never an undo item
    /// (`toile-find`).
    pub(super) find_hits: Vec<Id<Element>>,
    pub(super) find_focus: Option<Id<Element>>,
    /// The focus id awaiting a `SelectionStats` reply so the camera can recenter
    /// on it (`toile-find`). `FindResults` carries no geometry and the focus may
    /// be off-screen. So the view asks Logic for its bounds via
    /// `RequestSelectionStats`, and recenters when the answer lands.
    /// Distinguishes a find-driven stats request from a future status-bar one.
    pub(super) pending_find_focus: Option<Id<Element>>,

    /// Active inline text editor (sticky / text body, `toile-text-editing`).
    /// `None` when not editing. The view queues font-free edit intents here at
    /// input time and applies them during paint, when the `FontContext` is
    /// available (see `edit.rs`).
    pub(super) editor: Option<InlineEditor>,
    /// The target of the last write an editor sent, kept until the board
    /// refuses it as gone (`TOILE-UI-389`).
    pub(super) edit_written: Option<EditTarget>,
    /// The world box of the caption under edit, as last read on screen. A
    /// culled arrow keeps its editor at this box (`TOILE-UI-386`).
    pub(super) edit_caption_box: Cell<Option<Rect>>,
    /// How far, in screen pixels, the body under edit drops below the top of
    /// its box, as the last flush laid it out. A label is centred down its
    /// box, and its editor drops with it (`TOILE-UI-443`).
    pub(super) edit_drop: Cell<Px<ambre_core::Surface>>,
    /// The frame whose title is under edit, as the board last answered, off
    /// screen included. The title editor clears the selection, so it fetches
    /// its frame on its own, and a pan keeps it open (`TOILE-UI-390`).
    pub(super) edit_frame: Option<DisplayElement>,
    /// A freshly-created element (Sticky / Text tool) whose editor must open once
    /// the matching `DisplayViewport` has landed (nothing knows its geometry
    /// before then). Consumed at the end of `update`.
    pub(super) edit_pending_open: Option<Id<Element>>,
    /// The `correlate` token the Sticky / Text tool's `CreateElement` carried,
    /// so the deferred open claims that element and no other (`TOILE-UI-194`).
    /// `None` when no placement awaits its reply.
    pub(super) edit_open_on_create: Option<ambre_bus::Token<ElementCreation>>,
    /// The token of the frame just drawn, which the view selects once the
    /// reply names it (`TOILE-UI-549`).
    pub(super) select_on_create: Option<ambre_bus::Token<ElementCreation>>,
    /// What was typed for a new note or text before its editor opened, in
    /// order (`TOILE-UI-528`).
    pub(super) edit_typed: Vec<InputEvent>,
    /// The token the next placement's `CreateElement.correlate` carries.
    pub(super) next_create_token: ambre_bus::Token<ElementCreation>,
    /// The moment right after a paste of one note (`TOILE-UI-530`).
    pub(super) just_pasted: crate::ui::paste::JustPasted,
    /// The token of the next text pasted with HTML (`TOILE-UI-510`).
    pub(super) next_paste_token: ambre_bus::Token<TextPaste>,
    /// Deferred close: the editor commits its buffer as `SetText` and closes on
    /// the next paint (so any intents typed since the last paint flush first).
    pub(super) edit_closing: bool,
    /// Where the last paint laid out the editor's caret, in canvas pixels. The
    /// pipe sits there while a text is edited (`CHROME-007`).
    pub(super) caret_drawn: Option<ambre_draw::Rect>,
    /// A queued edit intent / open / close marked the editor overlay dirty
    /// (`toile-text-editing`).
    pub(super) edit_dirty: bool,
    /// Whether a pointer is down inside the editor (text selection drag).
    pub(super) edit_pointer_down: bool,
    /// Click-to-edit arming (Miro-style, `toile-text-editing`): set on a left press
    /// that lands on an already-selected Sticky / Text element. A click with the
    /// selection unchanged enters edit, and a drag does not (`TOILE-UI-547`).
    /// `None` when the press did not qualify.
    pub(super) click_edit_candidate: Option<Id<Element>>,
    /// The selection when the last duplicate or paste left (`TOILE-UI-548`).
    pub(super) copied_over: Option<Vec<Id<Element>>>,

    /// Last pointer position in screen (logical) pixels -- the zoom anchor.
    pub(super) last_pointer: Point,
    /// While panning (space-drag / Hand tool): the previous screen position.
    pub(super) panning: Option<Point>,
    /// The shared kinetic scroll: wheel glides, finger pans and the motion
    /// either leaves (`1-Foundations/ambre-spec-kinetic-scroll.md`).
    pub(super) kinetic: ambre_draw::kinetic::Kinetic,
    /// The role of the finger down, if any.
    pub(super) finger: Option<FingerRole>,
    /// The edge pan of a held gesture (`TOILE-UI-380`).
    pub(super) edge: ambre_draw::kinetic::EdgeScroll,
    /// Space held: a drag pans in any tool (`toile-viewport`).
    pub(super) space_down: bool,

    /// Wheel navigation preference (`toile-viewport`): `Auto` (default), or a
    /// forced `Mouse` / `Trackpad` set from the View menu.
    pub(super) pointer_mode: PointerMode,
    /// Whether this user shows the grid, toggled from the status bar. View
    /// state, never written to the board (`CHROME-149`).
    pub(super) grid: super::grid::GridShown,
    /// Whether this user's gestures land on the grid, toggled from the
    /// status bar. A setting of the account, never written to the board
    /// (`TOILE-UI-434`).
    pub(super) snap: super::grid::SnapToGrid,
    /// Latched device guess while `pointer_mode == Auto`. Starts `false` (trackpad,
    /// the gentler wrong default, `toile-viewport`) and flips to `true` on a
    /// confident mouse-wheel signature, back on a two-axis trackpad glide.
    pub(super) detected_mouse: bool,

    pub(super) text_input: TextInput,
    /// The view is a board embedded in another document, which owns the pipe.
    pub(super) embedded: bool,
    pub(super) perf_pub: PerfPublisher,
    pub(super) theme_ctl: ThemeControl,
    pub(super) theme: Theme,

    // Dirty-flag bookkeeping (`toile-board-rendering`).
    pub(super) needs_full: bool,
    /// A change drawn on the overlay alone, such as the selection: the frame
    /// redraws the overlay and reuses the content (`TOILE-UI-271`).
    pub(super) overlay_dirty: bool,
    pub(super) viewport_changed: bool,
    pub(super) data_dirty: bool,
    /// Coalesced viewport request: at most one `SetViewport` per frame.
    pub(super) pending_viewport: Option<Viewport>,
    /// The version of the last frame the view accepted. An older one is a
    /// stale answer, and the view drops it (`BUS-017`).
    pub(super) accepted_version: ambre_core::Seq<ambre_bus::ViewportVersion>,
    pub(super) initial_viewport_sent: bool,
    pub(super) fatal: bool,

    /// The copies of this board. The host drains the last one through
    /// [`poll_clipboard`](ToileView::poll_clipboard) and mirrors it to the OS
    /// clipboard inside the transient-activation window. A same-tab paste reads
    /// it at full fidelity (`toile-clipboard`).
    pub(super) copies: ambre_bus::KeptCopy,
    /// The steps of the copies of a chart as a picture that the host has not
    /// taken yet (`UI-THREAD-095`).
    pub(super) picture_steps: Vec<ambre_bus::PictureStep>,
    /// The mark of a chart the pointer rests on (`TOILE-UI-614`).
    pub(super) mark: Option<super::charts::Pointed>,

    /// Selection scope published to the DOM context menu each right-click
    /// (`toile-menus`): the view writes it, the chrome's entry `Memo`
    /// reads it to omit inapplicable rows. Leptos signal, so wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) ctx_scope: RwSignal<super::menu::CtxScope>,
    /// The context-menu command the shell forwards back into the view
    /// (`toile-menus`). `update` drains the menu id and resolves it against the
    /// live selection. The Logic thread never sees the selection, so the view
    /// attaches it. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) menu_cmd: RwSignal<Option<StaticKey<Commands>>>,
    /// The active tool, shared with the DOM tool palette
    /// (`toile-tools`). The palette buttons and the bare-key tool chords both
    /// write it, and the view applies it each frame in `update`. Tool selection
    /// is UI-only, canvas-local state (`toile-tools`), never a `ToileCommand`.
    /// Leptos signal, so wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) active_tool: RwSignal<Tool>,
    /// Position-dependent canvas cursor, shared with the chrome
    /// (`toile-tools`). The base cursor is a pure function of the active tool
    /// (`cursor_css`). A resting hover over a selection edge or corner
    /// overrides it with a directional resize or grab cursor. So does any
    /// resize, rotate or move in flight. The view writes it (`publish_cursor`),
    /// and the chrome's cursor `Effect` prefers it over `cursor_css` when
    /// `Some`. Leptos signal, so wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) cursor: RwSignal<Option<super::palette::CanvasCursor>>,
    /// Live zoom factor shared with the DOM zoom control and status bar
    /// (`toile-menus` / `toile-status-bar`): `1.0` = 100%. The view publishes
    /// the camera's zoom, and a preset the chip writes moves the camera.
    /// Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) zoom: RwSignal<ambre_core::Scale<ambre_core::Board, ambre_core::View>>,
    /// The look of the board the view publishes for the panel and the status
    /// bar. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) board: RwSignal<super::grid::BoardLook>,
    /// The zoom this view last published. A signal reading anything else was
    /// written by the chip, so the camera follows it. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) zoom_published: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
    /// Status-bar selection aggregates (`toile-status-bar`), shared with the
    /// DOM band. The view clears it to `None` on an empty selection: an
    /// empty-ids stats request would mean "whole board" to Logic. It must not
    /// go through the round trip. On a non-empty selection the shell fills it
    /// from the `SelectionStats` reply. Leptos signal, so wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) sel_stats: RwSignal<Option<super::status::SelStats>>,
    /// The selection's common style published to the DOM style inspector
    /// (`toile-styles`). The view derives it from its selection x last display
    /// and writes it, alongside `ctx_scope`. The inspector reads it to show
    /// values and mixed-state. `None` hides the panel. Leptos signal, so
    /// wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) style_model: RwSignal<Option<super::style::StyleModel>>,
    /// The writes of the panel and of the selection bar, one field each, in
    /// the order the user made them (`CHROME-688`). Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) panel_edits: RwSignal<Vec<super::panel::PanelEdit>>,
    /// The content-anchored floating selection toolbar's placement + flags
    /// (`toile-styles`), republished every frame so the bar follows the
    /// selection as the board pans and zooms (transform-synced). `None` hides
    /// it: an empty selection, an active gesture (move/resize/rotate), a pan,
    /// or an open inline editor. Leptos signal, so wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) float_bar: RwSignal<Option<super::floatbar::FloatBar>>,
    /// The comment panel's signals (`toile-comments`): the view publishes the
    /// list and the open thread it read back from Logic, and drains the panel's
    /// intents. The panel holds nothing of its own (`TOILE-UI-023`). Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) comments: super::comments::CommentSignals,
    /// The deck panel's signals (`toile-presentation`): the view publishes the
    /// frames it read back from Logic and drains the panel's intents. The panel
    /// holds nothing of its own. Wasm-only. Boxed, as `show_geo` is: a
    /// signal handle per panel control would widen every variant of the
    /// app's view enum.
    #[cfg(target_arch = "wasm32")]
    pub(super) deck: Box<super::deck::DeckSignals>,
    /// A file the shell read for the board (`toile-import-export`): a drop on
    /// the canvas, or a pick from the File menu. Drained each frame in `update`
    /// and sent to the importer at the world point under the drop
    /// (`TOILE-IO-023`). The shell owns the dialog and the bytes; the view owns
    /// the camera. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) dropped_file: RwSignal<Option<super::interop::DroppedFile>>,
    /// An embed the shell resolved for the board (`TOILE-086`, `TOILE-087`): a
    /// web address the user typed, or a document they picked. Drained each
    /// frame like [`Self::dropped_file`], and for the same reason. The shell
    /// owns both dialogs and the view owns the camera, so only the view can say
    /// where on the board the answer lands. Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) placed_embed: RwSignal<Option<super::embed::PlacedEmbed>>,
    /// A link edit the inspector emitted, drained in `update` and applied to the
    /// single selection as one `SetLink` (`toile-links`). The DOM panel cannot
    /// name the element, so the view attaches it.
    #[cfg(target_arch = "wasm32")]
    pub(super) set_link: RwSignal<Option<super::link::LinkEdit>>,
    /// A followed link the board cannot perform itself: the shell opens the tab
    /// or the document (`TOILE-065`, `TOILE-114`). Write-only from here.
    #[cfg(target_arch = "wasm32")]
    pub(super) followed_link: RwSignal<Option<super::link::ShellNav>>,
    /// The present mode and the find results, published for the chrome. The
    /// view keeps both, so it alone writes these signals (`UI-THREAD-003`).
    /// Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) present_mode: RwSignal<crate::message::PresentMode>,
    #[cfg(target_arch = "wasm32")]
    pub(super) find: crate::chrome::BoardFind,
    /// What the floating surfaces cover, as the chrome last measured it. Read
    /// when a fit lands, never written here (`ZOOM-011`). Wasm-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) cover: RwSignal<ambre_client_core::cover::Cover>,

    /// The anchor of a thread the panel opened (`TOILE-UI-309`), or the slide
    /// just added. It awaits the `SelectionStats` reply that carries its
    /// bounds, and the camera then comes to it. The same reply as the find focus, and the view
    /// reads it after. `cfg`-agnostic so the dispatch arm stays uniform.
    pub(super) pending_recentre: Option<Id<Element>>,

    /// Set while a Fit / Zoom-to-selection awaits the `SelectionStats` reply whose
    /// bounds it will frame (`toile-viewport`). The reply treats both the same
    /// way, fitting the returned bounds, so a flag suffices. The view reads it
    /// before the find-focus recenter that shares the same stats reply.
    /// `cfg`-agnostic so the dispatch arm stays uniform.
    pub(super) pending_fit: bool,

    /// The selection last reported to the status bar (`toile-status-bar`).
    /// `plan_repaint` re-requests `SelectionStats` whenever the live selection
    /// differs. The band's count and bounds then track every selection change
    /// (marquee, click, nudge) without a request threaded through each
    /// mutation site.
    pub(super) last_stats_sel: Vec<Id<Element>>,
    /// The lone selected element whose speaker notes the context panel asked
    /// for (`TOILE-UI-491`). The board answers for a frame alone.
    pub(super) watched_notes: Option<Id<Element>>,
    /// The frames the show plays, read off the last deck, whose pictures the
    /// Slides section and the presenter view draw (`TOILE-UI-495`).
    pub(super) pictured: Vec<Id<ambre_core::id::Frame>>,
    /// When the pictures of those frames are drawn again: once the board
    /// settles after a change (`TOILE-UI-495`).
    pub(super) picture_clock: crate::ui::deck::PictureClock,
    /// A board change landed while something is selected, so the selection's
    /// data may be stale: its lock, its box, its frame (`TOILE-UI-384`).
    /// `plan_repaint` asks again once, whatever number of changes landed.
    pub(super) selection_stale: bool,
    /// Set by `BoardChanged` while nothing is selected: the count of the
    /// board the band shows may have moved, so `update` asks again once
    /// (`TOILE-UI-435`).
    pub(super) board_count_stale: bool,
    /// The list of the open comments panel. The next frame reads a stale one
    /// again, once (`TOILE-UI-310`).
    pub(super) comment_list: CommentList,
    /// The next `SelectionData` answers a new selection, so it is announced.
    /// A refresh of the same selection is not (`selection_stale`).
    pub(super) announce_next_data: bool,
    /// The arrows announced last, so a change of them alone is announced too
    /// (`TOILE-UI-562`).
    pub(super) announced_arrows: Vec<Id<Connector>>,

    /// The render-thread mirror of remote peer presence (`toile-presence`):
    /// cursors, selection ghosts, live strokes and laser trails, keyed by
    /// canonical `Id<User>`. Fed by `ToileEvent::PeerPresence` and painted in the
    /// overlay pass. SYNC P4 gates end-to-end multi-user, because it resolves
    /// the `pub_key` -> `Id<User>` that keys an inbound sample. Synthetic events
    /// exercise the render pass meanwhile.
    pub(super) presence: PeerCursors,
    /// The broadcast schedule for this peer's own presence
    /// (`toile-presence`, `TOILE-UI-073`): it decides whether the sample built
    /// this frame is worth sending, and holds nothing else.
    pub(super) presence_out: PresenceSender,

    /// Presentation focus mode (`toile-presentation`): driven by
    /// `PresentModeChanged`, it makes the content pass hide the board grid so the
    /// audience sees only the slide. Pure-UI, never synced.
    pub(super) present: PresentMode,
    /// The in-flight slide transition (`toile-presentation`), built on a
    /// `SlideChanged` event and advanced each `plan_repaint` until done. It
    /// glides the camera to the active frame, and it drives the Smart Animate
    /// content overrides. `None` when the deck is idle.
    pub(super) transition: Option<Transition>,
    /// The show's own state: a typed number, the grid, the blank screen and
    /// the laser (`toile-presentation`, section 4). Reset on each change of mode.
    pub(super) show: crate::ui::show::ShowState,
    /// The slide on screen and the deck's length, read off the last
    /// `SlideChanged`, so a key of the show knows where it stands.
    pub(super) show_at: crate::message::SlidePosition,
    /// The touch in flight on the show and the frames the stage clips to.
    /// Boxed: the view is a variant of the app's view enum, and the boxes of
    /// a show it never plays need not widen every variant.
    pub(super) show_geo: Box<crate::ui::show::ShowGeometry>,
    /// The motion of the page, which cuts a slide change when reduced
    /// (`TOILE-UI-474`). The wasm build reads it at each slide change.
    pub(super) motion: crate::ui::show::Motion,
    /// Whether the presenter view was asked for, which the host tests read;
    /// the wasm build asks the chrome through its signal.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) presenter_view_asked: crate::ui::PanelState,
    /// What the two panels show, which a host test reads in place of the
    /// chrome's signals.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(super) host: super::panels::HostPanels,
    /// Smart Animate overrides to paint this frame, keyed by element id, rebuilt
    /// from the active `transition` each frame and cleared when it completes. The
    /// content pass looks each element up here before falling back to its static
    /// display (`toile-presentation`).
    pub(super) anim_overrides: HashMap<Id<Element>, AnimatedElement>,

    /// Live transform overrides for the in-flight Select gesture
    /// (`toile-tools`). These are the resized, rotated or moved elements
    /// painted at their preview transform before the command commits on
    /// release. Rebuilt each pointer event from `machine.gesture_overrides`,
    /// cleared on release, cancel or tool switch. The drag stays 100% local and
    /// sends no `send_edit`, so the preview is instant and never touches the
    /// CRDT. The single command still commits on `pointer_up`. Mutually
    /// exclusive with `anim_overrides`: a slide transition and a manual gesture
    /// never run together.
    pub(super) gesture_overrides: HashMap<Id<Element>, AnimatedElement>,

    /// True between committing a transform gesture on release and the arrival of
    /// the recomputed `ViewportData` that carries the new geometry
    /// (`toile-tools`). While set, the view holds `gesture_overrides` as an
    /// *optimistic* preview, so the object keeps its released position and
    /// size. Without it the object snaps back to the pre-commit geometry for
    /// the frames the Logic round-trip takes, which reads as a flicker. The
    /// next display update clears the flag and the overrides together.
    pub(super) gesture_commit_pending: bool,

    /// The creation sent and not yet shown: its draft stays on screen and
    /// the board input waits behind it (`TOILE-UI-464`, `TOILE-UI-465`).
    pub(super) landing: Option<super::landing::Landing>,
    /// The input a landed creation released (`TOILE-UI-465`), or that waits
    /// for the answer to a select-all (`TOILE-UI-541`). The board takes it in
    /// order once the drain of the frame ends.
    pub(super) replay: std::collections::VecDeque<super::landing::Held>,
    /// The charts of the last frame, laid out.
    pub(super) charts: crate::ui::walk::ChartLayouts,

    /// Decoded image pixels keyed by media hash, passed to the content walk so
    /// `Image` elements paint real pixels (`toile-media`). Each holds the
    /// thumbnail first, then the full picture while the frame wants it sharp
    /// (`TOILE-IO-035`). An unresolved image paints a placeholder box.
    pub(super) images:
        HashMap<ambre_core::Validated<ambre_core::ContentHash>, render::DecodedImage>,
    /// Addresses already asked for and not yet answered. The view asks for a
    /// picture once rather than on every frame that fails to paint it. An
    /// address the document cannot resolve never gets an answer and stays here.
    /// That is what stops the view asking again for a picture that is not there
    /// (`toile-media`).
    pub(super) media_requested: HashSet<ambre_core::Validated<ambre_core::ContentHash>>,
    /// A media request the queue dropped. The next frame offers it again
    /// (`BUS-024`): a viewport reply may never come to ask for it.
    pub(super) media_retry: bool,
    /// The pictures that paint their stored file in place of their thumbnail
    /// (`TOILE-IO-207`).
    pub(super) sharp: crate::ui::sharp::SharpPictures,

    /// Which `doc_embed` holds input focus, and the click-vs-drag arbitration
    /// that decides it (`toile-embeds`, "Input focus"). View-local,
    /// never CRDT. While an embed holds focus, `FrameHost` maps canvas input
    /// into that child and calls the child view's own `handle_input`. This view
    /// forwards nothing itself, because it cannot name the child's command type
    /// (`toile-embeds`, "Command routing").
    pub(super) embed_focus: embed::EmbedFocus,
    /// The child sync sessions behind the visible `doc_embed`s, with the close
    /// debounce that keeps a pan from thrashing them (`toile-embeds`,
    /// "Opening the child").
    pub(super) embed_sessions: embed::EmbedSessions,
    /// The child document that took the last input event
    /// (`toile-embeds`, "Input focus"), or `None` when the board
    /// consumed it. Set by `handle_input`, read once by `FrameHost` right after,
    /// which forwards the (coordinate-remapped) event to that child's own view.
    /// View-local, never CRDT.
    pub(super) child_route: Option<Id<Element>>,

    /// The latest frame timestamp (ms), captured in `plan_repaint`, used to blink
    /// the inline-edit caret (`toile-text-editing`). Paint has no clock of its own,
    /// so the per-frame hook stashes it here.
    pub(super) frame_now: Instant<PageLoad>,
}

/// The topmost element under a canvas point, through the camera
/// (`UI-THREAD-001`).
impl ambre_draw::HitTest for ToileView {
    type Target = Id<Element>;

    fn hit_test(
        &self,
        at: ambre_core::Point<ambre_core::Px<ambre_core::View>>,
    ) -> Option<Id<Element>> {
        let at = Point::new(f64::from(at.x.get()), f64::from(at.y.get()));
        self.element_at(self.cam.screen_to_world() * at)
    }
}
