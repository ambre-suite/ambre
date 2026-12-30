//! The view of a sheet: a virtual-scroll grid, a variant of the launcher's
//! `AppView`. Each sibling module holds one slice of its `impl`.

use super::*;
use crate::message::{TrameCommand, TrameEvent};
#[cfg(target_arch = "wasm32")]
use crate::render::FormulaAction;
use crate::render::TextPass;
use crate::ui::grid::{AxisPos, CellEditor, HeaderHit, TrameUiState};
use crate::ui::renderer::DrawStats;
use crate::{CellRect, Col, MergeSpan, Row};
use ambre_bus::{Feed, Outbox};
use ambre_canvas::{
    AnchorPublisher, BusyPublisher, FilterOpenPublisher, InputEvent, ListOpenPublisher,
    PerfPublisher, TextInput, Theme, ThemeControl,
};
use ambre_core::id::{Document, Id};
use ambre_core::index::{Delta, Pos};
use ambre_core::{FracMs, Instant, PageLoad, TimeSpan};
use ambre_draw::Clock;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::RwSignal;

ambre_core::define_flag! {
    /// Whether the grid shows the content the Logic thread holds.
    pub(super) enum WindowRead {
        /// The first window, or the one a change owes, has not come.
        Stale,
        /// Each window asked for came.
        Current,
    }
}

/// Caret blink half-period: the standard ~530 ms on/off toggle (period ~1.06 s).
pub(super) const BLINK_PERIOD: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(530.0);

/// Result of folding the pixel accumulator into a viewport pan.
pub(crate) enum ScrollOutcome {
    /// Less than a whole row/col accumulated; nothing to do yet.
    Idle,
    /// The viewport moved.
    Moved,
    /// A full row/col was due but the viewport is pinned against a grid border.
    Edge,
}

/// The text an edit session started from (`TRAME-UI-252`).
pub(crate) struct EditSeed {
    /// The session that opened on it.
    pub(super) session: ambre_bus::Token<crate::EditSession>,
    /// The text the grid held for the cell, which may be old.
    pub(super) seen: String,
    /// The text the cell holds, once the Logic thread answers that `seen` is
    /// an old one.
    pub(super) held: Option<String>,
}

/// Trame's view: a virtual-scroll spreadsheet grid (an `AppView::Trame`).
/// What a bare arrow does while a session is open (`TRAME-UI-214`), as the
/// Enter and Edit modes of Excel and Calc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum EditMode {
    /// The session opened on a typed character: an arrow commits and moves.
    Enter,
    /// The session opened on `F2`, a double-click or the formula bar: an
    /// arrow moves the caret.
    #[default]
    Edit,
    /// The session opened on a typed formula: an arrow picks a cell where a
    /// reference may stand, and moves the caret elsewhere (`TRAME-UI-363`).
    Formula,
}

impl EditMode {
    /// The mode a session opened by typing `first` starts in. An arrow in a
    /// formula never commits it half typed.
    #[must_use]
    pub(crate) fn typed(first: &str) -> Self {
        if first.starts_with('=') {
            Self::Formula
        } else {
            Self::Enter
        }
    }

    /// The other mode of a session that holds `text`: `F2` inside a session
    /// toggles it.
    #[must_use]
    pub(crate) fn toggled(self, text: &str) -> Self {
        match self {
            Self::Enter | Self::Formula => Self::Edit,
            Self::Edit => Self::typed(text),
        }
    }
}

/// A deferred cell-edit commit (applied at the next paint, after the editor
/// flushes its queued intents). Set by grid keys / clicks that finish an edit.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PendingCommit {
    /// Commit and go to the next row (Enter).
    Enter,
    /// Commit and go to the next column (Tab).
    Tab,
    /// Commit and move the cursor by rows and columns (an arrow).
    Nav(Delta<Row>, Delta<Col>),
    /// Commit in place, cursor unchanged (a click / right-click elsewhere; the
    /// click's own selection has already moved the active cell).
    Stay,
    /// Commit the value into every selected cell (Ctrl/Cmd+Enter).
    Fill,
}

pub struct TrameView {
    /// The document this view renders (from the active route).
    pub(super) document_id: Id<Document>,
    /// The one send path to the Logic thread. It keeps a lossless command a
    /// full queue could not take, and offers it again on a later frame
    /// (`BUS-011`). It drops a lossy one (`BUS-023`).
    pub(super) outbox: Outbox<TrameCommand>,
    /// The busy level the chrome reads while the outbox holds anything
    /// (`BUS-016`).
    pub(super) busy_pub: BusyPublisher,
    /// Inbound queue from the Logic thread, drained each frame in `update`.
    pub(super) from_logic: Feed<TrameEvent>,

    /// Grid navigation + cell cache.
    pub(super) state: TrameUiState,

    /// Transparent textarea pipe (keyboard + IME + clipboard). The view focuses
    /// it on a content click and slides it to the caret during an edit session.
    pub(super) text_input: TextInput,
    /// Publishes the active cell's on-screen anchor (CSS px) so the chrome can
    /// transform-sync a floating selection toolbar onto it.
    pub(super) anchor: AnchorPublisher,
    /// Last anchor published, so it is only re-published on change.
    pub(super) last_anchor: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    /// Publishes the per-frame perf snapshot (fps + timings) so the DOM status
    /// bar can render it -- the HUD left the wgpu overlay (`trame-status-bar`).
    pub(super) perf_pub: PerfPublisher,
    /// One-shot canvas->launcher signal raised when an in-canvas autofilter button is
    /// clicked (`trame-shared-filter`). The launcher consumes it to open the DOM
    /// `FilterPopover` over the active cell. That is the same path as the context-menu
    /// "Filter by column" entry, so there is one filter code path.
    pub(super) filter_open: FilterOpenPublisher,
    /// The intent the arrow of a list cell, or Alt+Down, raises: the launcher
    /// opens the dropdown of its values (`TRAME-UI-247`).
    pub(super) list_open: ListOpenPublisher,
    /// Status-bar selection aggregates signal (`trame-status-bar`). The view
    /// clears it to `None` on a single-cell selection. The Logic round-trip
    /// (`RequestSelectionStats` -> `SelectionStats`) sets it from the launcher's
    /// event loop on a multi-cell one. Browser-only, like the formula signals.
    #[cfg(target_arch = "wasm32")]
    pub(super) sel_stats: RwSignal<Option<crate::chrome::SelStats>>,
    /// Which surface the last right-click landed on (cell vs header), published
    /// so the launcher swaps the context-menu layout (`trame-context-menu`). Set in
    /// the right-click `PointerDown` handler, which runs synchronously before the
    /// DOM `contextmenu` listener opens the menu. Browser-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) ctx_scope: RwSignal<crate::ui::grid::MenuScope>,
    /// The scope the last right-click resolved, kept on every target so a
    /// host test reads what the browser would publish (`TRAME-UI-117`).
    pub(super) menu_scope: crate::ui::grid::CtxScope,
    /// The point the last menu key named, kept on every target so a host test
    /// reads where the shell would open the menu (`TRAME-UI-189`).
    pub(super) menu_key_at: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,

    /// Shared theme switch (chrome toggles it, the canvas reads it).
    pub(super) theme_ctl: ThemeControl,
    /// Theme used to render the last frame; a change forces a full repaint.
    pub(super) theme: Theme,
    /// Formula bar DOM signals (HTML `input`, synced with in-cell editor).
    /// Only present in the browser; native headless tests skip them.
    #[cfg(target_arch = "wasm32")]
    pub(super) formula_ref: RwSignal<String>,
    #[cfg(target_arch = "wasm32")]
    pub(super) selection_ref: RwSignal<crate::ui::panel::PanelSelection>,
    #[cfg(target_arch = "wasm32")]
    pub(super) range_bar: RwSignal<Option<crate::ui::panel::RangeBarAnchor>>,
    /// The chart the user selected, published for the context panel.
    #[cfg(target_arch = "wasm32")]
    pub(super) object_panel: RwSignal<Option<crate::ui::picture_panel::ObjectPanel>>,
    #[cfg(target_arch = "wasm32")]
    pub(super) sheet_setup: RwSignal<Option<crate::ui::panel::ActiveSheet>>,
    #[cfg(target_arch = "wasm32")]
    pub(super) formula_text: RwSignal<String>,
    /// The formula bar the sync reads and writes. In the browser the frame
    /// copies the signals in before the sync and back out after it.
    pub(super) formula: FormulaBar,
    #[cfg(target_arch = "wasm32")]
    pub(super) formula_action: RwSignal<Option<FormulaAction>>,
    /// What the open session holds, published for the formula bar.
    #[cfg(target_arch = "wasm32")]
    pub(super) live_edit: RwSignal<crate::ui::completion::LiveEdit>,
    /// Grid zoom factor (`1.0` = 100%) shared with the status-bar zoom menu
    /// (`trame-status-bar`). The menu writes it, and the view polls it each frame
    /// and applies it via [`set_zoom`](Self::set_zoom). Browser-only, like the
    /// formula signals; pure local view state, never synced.
    #[cfg(target_arch = "wasm32")]
    pub(super) zoom_sig: RwSignal<ambre_core::Scale<ambre_core::Doc, ambre_core::View>>,
    /// The look the two toggles of the status bar write, which the view polls
    /// each frame, as it polls the zoom (`CHROME-276`).
    #[cfg(target_arch = "wasm32")]
    pub(super) look_sig: RwSignal<crate::ui::grid::GridLook>,
    #[cfg(target_arch = "wasm32")]
    pub(super) view_cmd: RwSignal<Option<ambre_core::StaticKey<ambre_core::Commands>>>,
    /// The pictures of a drop, until the next frame takes them.
    #[cfg(target_arch = "wasm32")]
    pub(super) dropped: RwSignal<Option<super::DroppedPictures>>,
    /// What the floating surfaces cover, as the chrome last measured it.
    #[cfg(target_arch = "wasm32")]
    pub(super) cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The active sheet, the filter flag and the find counter, published for
    /// the chrome. The view keeps each of them, so it alone writes these
    /// signals (`UI-THREAD-003`). Browser-only, like the formula signals.
    #[cfg(target_arch = "wasm32")]
    pub(super) active_sheet: RwSignal<Id<ambre_core::id::Sheet>>,
    #[cfg(target_arch = "wasm32")]
    pub(super) filter_active: RwSignal<crate::chrome::SheetFilter>,
    #[cfg(target_arch = "wasm32")]
    pub(super) place: RwSignal<crate::ui::why_off::Place>,
    #[cfg(target_arch = "wasm32")]
    pub(super) find: ambre_chrome::FindPort,
    /// The address of a followed link, for the shell to open (`TRAME-UI-217`).
    /// The view writes it and never reads it back. Browser-only.
    #[cfg(target_arch = "wasm32")]
    pub(super) followed: RwSignal<Option<ambre_core::LinkUrl>>,
    /// Active in-cell edit session, or `None` in navigation mode.
    pub(super) editor: Option<CellEditor>,
    /// The token the next edit session opens under. Each session takes it and
    /// moves it on, so an event about a closed session matches no open editor.
    pub(super) next_edit_session: ambre_bus::Token<crate::EditSession>,
    /// The text the open session started from, while the Logic thread may
    /// answer that the cell holds another one (`TRAME-UI-252`). `None` for a
    /// session that replaces its cell.
    pub(super) seed: Option<EditSeed>,
    /// The texts no cell took, each with the session it was typed in. The
    /// editor opens on them again, one after the other (`TRAME-UI-176`).
    pub(super) lost_edits: Vec<(ambre_bus::Token<crate::EditSession>, String)>,
    /// The session whose cell is gone, while its editor is open.
    pub(super) gone_session: Option<ambre_bus::Token<crate::EditSession>>,
    /// The layout of the lines the grid shows, once a peer moved them
    /// (`TRAME-UI-282`).
    pub(super) layout: Option<ambre_core::Seq<crate::message::LineLayout>>,
    /// A commit requested from a grid key / click, deferred to the next paint. The
    /// shared editor applies edits only at paint-time flush, since a `FontContext`
    /// is live only then. The buffer is not final when the key is handled, so the
    /// commit runs after `draw_edit` flushes. `None` when no commit is pending.
    pub(super) pending_commit: Option<PendingCommit>,
    /// The keys and texts typed while a commit waits for the paint flush. They
    /// belong after the commit, so the flush replays them once it ran
    /// (`TRAME-UI-183`).
    pub(super) deferred_input: Vec<InputEvent>,
    /// True while the pointer is dragging out a text selection inside the open
    /// editor (between a press in the cell and its release).
    pub(super) editor_text_drag: bool,
    /// What an arrow does in the open session: commit and move, or move the
    /// caret (`TRAME-UI-214`). `F2` turns one into the other.
    pub(super) edit_mode: EditMode,
    /// The reference the last press or arrow wrote in the open formula. The
    /// next one replaces it (`TRAME-UI-367`).
    pub(super) pick: Option<Pick>,
    /// What the user did in the list of functions (`TRAME-UI-372`).
    pub(super) offering: Option<Offering>,
    /// Where the last paint drew the edit field.
    pub(super) editor_field: Option<ambre_draw::Rect>,
    /// True while the pointer is dragging out a grid cell-range selection in
    /// navigation mode (between a press on a cell and its release). Pointer
    /// moves while set extend the live selection rectangle.
    pub(super) selecting_drag: bool,
    /// In-progress whole-axis (column/row) selection drag from a header body
    /// (`trame-selection`), or `None`. Holds which axis is being swept; pointer
    /// moves extend the band to the column/row under the cursor.
    pub(super) axis_drag: Option<crate::ui::grid::SelKind>,
    /// In-progress header-boundary resize drag (`trame-resize`), or `None`.
    /// Holds the [`HeaderHit::ColBorder`] / [`HeaderHit::RowBorder`] being dragged
    /// so the release knows which column/row to resize; pointer moves update the
    /// live guide line ([`TrameUiState::resize_preview`]).
    pub(super) resize_drag: Option<HeaderHit>,
    /// A column auto-fit whose whole content the Logic thread returned
    /// (`TRAME-UI-128`). It awaits the font context of the next
    /// [`paint_content`](Self::paint_content), which owns the measurement.
    pub(super) pending_column_fit: Option<(Pos<Col>, Vec<crate::DisplayCell>)>,
    /// In-progress autofill drag from the fill handle, or `None`
    /// (`trame-autofill`). Holds the source rectangle the drag started from and
    /// the source block granularity. That is [`MergeSpan::CELL`] for a plain
    /// cell, or the merge span for a merged-cell source so the drag snaps block by
    /// block. Ctrl is read at *release* time, so toggling it mid-drag counts. It
    /// forces Copy on a multi-cell source and a +1 numeric Series on a single-cell
    /// one, Excel-style. Pointer moves grow [`TrameUiState::fill_preview`] and the
    /// release emits a `FillRange`.
    pub(super) fill_drag: Option<(CellRect, MergeSpan)>,
    /// In-progress Excel-style header reorder drag, or `None`. Holds the grabbed
    /// origin column or row.
    /// Pointer moves update the [`TrameUiState::reorder_preview`] insertion slot,
    /// and the release emits a `MoveColumn` / `MoveRow` (a no-op if it lands back
    /// on the origin). Armed only when the press lands on an already-selected
    /// header body, so a plain click still selects/extends the axis.
    pub(super) reorder_drag: Option<AxisPos>,
    /// The cursor currently set on `#ambre-canvas` from bare hover feedback
    /// (`trame-resize`, `trame-autofill`). Tracked to avoid redundant DOM
    /// writes every move.
    pub(super) hover_cursor: GridCursor,
    /// The edit overlay changed this frame (keystroke, caret move, IME pass).
    pub(super) edit_dirty: bool,
    /// Caret blink phase: `true` = caret drawn. Toggled every `BLINK_PERIOD`, reset
    /// to `true` (solid) on any edit interaction, as platforms do.
    pub(super) caret_on: bool,
    /// Where the last paint laid out the in-cell caret, in canvas pixels. The
    /// pipe sits there while a cell is edited (`CHROME-007`).
    pub(super) caret_drawn: Option<ambre_draw::Rect>,
    /// The clock's time of the last blink toggle (or blink reset).
    pub(super) last_blink: Instant<PageLoad>,
    /// The clock's time of the input awaiting its caret paint, set by an edit
    /// interaction and consumed once the caret is next drawn. This is the
    /// keydown->caret latency probe, against the keystroke-to-draft budget of
    /// `ambre-spec-budgets.md`. `None` when idle.
    pub(super) pending_input_mark: Option<Instant<PageLoad>>,

    /// The one clock the view reads: the blink, the scroll, the latency probe
    /// and the renderer's sub-phase timings. The page's on screen, a test's
    /// natively.
    pub(super) clock: Box<dyn Clock>,

    pub(super) text_pass: TextPass,
    /// Per-frame sub-phase breakdown produced by the renderer, shown on the HUD.
    pub(super) draw_stats: DrawStats,
    pub(super) initial_viewport_sent: bool,
    /// The language of the interface the Logic thread was last told.
    pub(super) told_language: ambre_commands::Locale,
    /// Whether the grid shows the content the Logic thread holds.
    pub(super) window: WindowRead,
    /// A selection-statistics request the queue refused, still owed to the
    /// band. Each frame offers it again until it leaves (`TRAME-UI-185`).
    pub(super) stats_owed: bool,

    /// Latest viewport request awaiting send, coalesced to <=1 per frame so a
    /// fast key-repeat can't outrun the Logic thread. Set in `handle_input`,
    /// flushed in `update`. Only the newest is kept (it carries the highest
    /// `version`, which supersedes any it replaces).
    pub(super) pending_viewport: ViewportQueue,
    /// Set once the inbound Logic queue disconnects (Logic thread gone) or a
    /// [`UiEvent::FatalError`] arrives. Halts all further sends; logged once.
    pub(super) fatal: bool,

    // -- Dirty-rect bookkeeping -------------------------------------------------
    /// Cells layer needs a full repaint (resize, text toggle, first frame).
    pub(super) needs_full: bool,
    /// Scroll/cursor changed this frame; the delta decides Scroll vs Full.
    pub(super) viewport_changed: bool,
    /// New cell data landed; promotes to Full only when no scroll happened.
    pub(super) data_dirty: bool,
    /// Last rendered scroll position, used to compute the scroll delta.
    pub(super) prev_top_row: Pos<Row>,
    pub(super) prev_left_col: Pos<Col>,

    // -- Wheel / touchpad scroll ------------------------------------------------
    /// The scroll motion, built apart from the browser so a native test drives
    /// it (`scroll.rs`).
    pub(super) scroll: scroll::GridScroll,
    /// Where a held selection or fill drag last pointed.
    pub(super) drag_point: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
    /// The last point the pointer was seen at, the anchor of a wheel zoom
    /// (`ZOOM-003`).
    pub(super) pointer: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,

    /// The ticket of the last grid copy, when it was a cut. A paste of that
    /// copy asks the Logic thread to move the block, and the Logic thread
    /// says whether it still can (`TRAME-386`). `None` once Escape or another
    /// copy took the cut back.
    pub(super) cut_pending: Option<ambre_bus::CopyTicket>,

    /// The copy the Logic thread keeps a chart under, while it is the last one.
    pub(super) chart_held: Option<ambre_bus::CopyTicket>,

    /// The copies of this grid. The host drains the last one through
    /// [`poll_clipboard`](TrameView::poll_clipboard) and mirrors it to the OS
    /// clipboard inside the transient-activation window. A same-tab paste reads
    /// it at full fidelity, whatever became of the OS custom MIME type
    /// (`trame-clipboard`).
    pub(super) copies: ambre_bus::KeptCopy,

    /// The steps of the copies of a chart as a picture that the host has not
    /// taken (`UI-THREAD-095`).
    pub(super) picture_steps: Vec<ambre_bus::PictureStep>,
}
