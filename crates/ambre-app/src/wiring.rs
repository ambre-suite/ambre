//! The signal holder of the shell: each signal the relay writes and the
//! shell reads, cloned into each closure that needs one. The driver reads
//! this struct as the signal holder of the shell (`UI-THREAD-059`).

use super::*;

/// The handles the boot builds once and hands to the shell and the relay.
#[derive(Clone)]
pub(super) struct Wiring {
    pub(super) to_logic: outbox::ShellOutbox,
    pub(super) theme_ctl: ambre_canvas::ThemeControl,
    /// The settings of the account once the settings document answers. The
    /// header glyph and the context panel follow them.
    pub(super) account_settings: RwSignal<Option<ambre_client_core::UserSettings>>,
    /// Toile's Undo/Redo availability signals, resolved from its own store so the
    /// menu bar disables the two rows from the Logic thread's `UndoState` alone
    /// (`UNDO-006`).
    pub(super) toile_toggles: toile_chrome::Toggles,
    /// The active cell's rich formatting, driving the formatting toolbar's
    /// font/size selects, colour pickers, alignment, number format, borders, wrap
    /// and underline controls (`trame-cell-styles`). Fed by `TrameEvent::StyleApplied`.
    pub(super) style_state: trame_chrome::StyleState,
    /// Transient notifications (ARIA live region).
    pub(super) toasts: Toasts,
    /// Signed-in user's display name; `None` = signed out.
    pub(super) username: RwSignal<Option<ambre_core::Validated<ambre_core::DisplayName>>>,
    /// The user's documents (landing list).
    pub(super) docs: RwSignal<Vec<DocItem>>,
    /// Members of the active document (share dialog). Populated by the switchboard on `DocumentMembers`; empty until the dialog requests the list.
    pub(super) members: RwSignal<Vec<MemberInfo>>,
    /// Pending TOFU trust prompt (`ambre-spec-key-verification.md`), or `None` when no
    /// invitation is awaiting the user's fingerprint decision. Set by the relay on
    /// a New/Changed key; the confirmation dialog in `AppRoot` reads it.
    pub(super) tofu_prompt: RwSignal<Option<TofuPrompt>>,
    /// Set by `AppRoot` when the user confirms a TOFU prompt. The relay polls it,
    /// pins the key in `trusted_keys`, and dispatches phase 2 of the invite.
    pub(super) tofu_confirm: RwSignal<Option<TofuPrompt>>,
    /// Set by the landing's file picker with a plaintext `.ambre` container.
    /// The relay polls it and stores the payload sealed (`RESID-025`).
    pub(super) opened_file: RwSignal<Option<platform::OpenedFile>>,
    /// The keys faces of the launcher: the setup, the words and the recovery.
    pub(super) keys: account::KeysSignals,
    /// Role selected in the invite form, carried across the two-phase invite. The
    /// phase-1 `FetchInviteeKey` does not carry it, so both the confirm path and
    /// the auto-proceed (Trusted) path grant the intended role.
    pub(super) invite_role: RwSignal<Role>,
    /// The last invite this page sent, whose link the share dialog shows
    /// (`SYNC-245`). Set by the switchboard when the invite lands.
    pub(super) invite_link: RwSignal<Option<shell::InviteLink>>,
    /// The signed-in user, set on `SessionReady`. The share dialog reads it to
    /// tell the user's own row from the others (`SYNC-141`).
    pub(super) me: RwSignal<Option<Id<User>>>,
    /// The collaborators with a session open on a document, and that
    /// document, which the header shows left of Share (`CHROME-264`).
    pub(super) peers: RwSignal<Option<crate::shell::DocPeers>>,
    /// The keys gate of the home screen (`CHROME-097`, `CHROME-098`).
    pub(super) gate: keys_gate::KeysGate,
    /// What the home keeps for the session: the first listing, the owners.
    pub(super) home: home::HomeState,
    /// Whether the server enables dev login; `None` until `/api/auth/config` answers.
    pub(super) dev_mode: RwSignal<Option<landing::SignInMode>>,
    /// The currently routed document, or `None` on the landing route. Read by
    /// every command trigger so it targets the active document.
    pub(super) current_doc: RwSignal<Option<Id<Document>>>,
    /// Formula bar: active cell reference label (for example "B2").
    pub(super) formula_ref: RwSignal<String>,
    /// The reference of the selection the context panel names (for example
    /// "B2:D5").
    pub(super) selection_ref: RwSignal<ambre_trame::ui::panel::PanelSelection>,
    /// Where the Trame range bar sits, in view pixels; `None` hides it.
    pub(super) range_bar: RwSignal<Option<ambre_trame::ui::panel::RangeBarAnchor>>,
    /// The page setup and the frozen pane of the active Trame sheet, which
    /// the context panel shows.
    pub(super) sheet_setup: RwSignal<Option<ambre_trame::ui::panel::ActiveSheet>>,
    /// Formula bar: cell raw text / live edit buffer.
    pub(super) formula_text: RwSignal<String>,
    /// Formula bar: commit/cancel action from the HTML input.
    pub(super) formula_action: RwSignal<Option<FormulaAction>>,
    /// Shared filter popover open state (`trame-shared-filter`); `None` = closed.
    pub(super) filter_popover: RwSignal<Option<trame_chrome::FilterPopoverState>>,
    /// The active column's distinct visible values, feeding the popover's "by
    /// values" list. Set by the switchboard on `TrameEvent::ColumnValues`.
    pub(super) filter_values: RwSignal<Vec<String>>,
    /// Find/replace panel open state (`trame-find-replace`); `None` = closed.
    pub(super) find_state: RwSignal<Option<trame_chrome::FindReplaceState>>,
    /// Last `FindResult` summarized for the panel's "k/n" counter. Published
    /// by the Trame view, which keeps the match set.
    pub(super) find_result: RwSignal<Option<trame_chrome::FindPosition>>,
    /// The type of the booted view, Trame on the landing route. The chrome
    /// layer is still largely Trame-shaped. A Toile board swaps in its own
    /// panels (the Find panel, `toile-find`), and a Prose page its status
    /// figures. A Murmure page lays out its channel list, its channel and its
    /// thread (the Murmure layout spec). Cross-type in-session navigation
    /// reloads the page, so it is fixed per page load.
    pub(super) booted: ambre_bus::DocType,
    /// The five figures of the open Prose document, for the status bar slot
    /// (`PROSE-FEAT-040`). Published by the Prose view.
    pub(super) prose_figures: RwSignal<Option<ambre_prose::ui::state::StatusFigures>>,
    /// The page zoom of the open Prose document, for the zoom chip of the
    /// status bar slot (`CHROME-206`). The chip writes it, the view applies it.
    pub(super) prose_zoom: RwSignal<Scale<Doc, View>>,
    /// The comment panel and the suggestion popover of the open Prose
    /// document (`PROSE-UI-050`, `PROSE-UI-052`). Published by the Prose view.
    pub(super) prose_signals: host::ProseSignals,
    /// Toile Find panel open flag (`toile-find`); Ctrl+F sets it.
    pub(super) find_state_toile: RwSignal<toile_chrome::FindPanelState>,
    /// Last Toile `FindResults` (hits + focus), feeding the panel's counter and
    /// step origin. Published by the board view, which keeps the hits.
    pub(super) find_result_toile: RwSignal<Option<ambre_toile::message::FindResults>>,
    /// Presenter overlay panel open flag (`toile-presentation`). Published by
    /// the board view on `ToileEvent::PresentModeChanged`, as the mode it
    /// adopted.
    pub(super) present_toile: RwSignal<PresentMode>,
    /// Active slide and deck length feeding the presenter panel's `k / n`
    /// counter. Set by the relay on the enriched `ToileEvent::SlideChanged`.
    pub(super) presenter_slide: RwSignal<SlidePosition>,
    /// Active slide's speaker notes, re-seeded on each slide change; the panel
    /// editor diffs against it and emits `EditNotes`.
    pub(super) presenter_notes: RwSignal<String>,
    /// "Follow presenter" role signals (`toile-presentation`). `broadcasting`
    /// mirrors the local broadcast toggle, `following` the active follow target,
    /// and `presenter_peer` the latest peer seen broadcasting (drives the panel's
    /// Follow affordance).
    pub(super) broadcasting_toile: RwSignal<Broadcast>,
    /// Whether the next show starts live: the Live switch of the Present menu
    /// (`toile-presentation`).
    pub(super) live_start_toile: RwSignal<Broadcast>,
    pub(super) following_toile: RwSignal<Option<Id<User>>>,
    pub(super) presenter_peer_toile: RwSignal<Option<Id<User>>>,
    /// Toile right-click context-menu scope (`toile-menus`): the canvas view
    /// publishes it on each right-click. The shell's entry `Memo` reads it to build
    /// the menu, omitting inapplicable rows.
    pub(super) toile_ctx_scope: RwSignal<ambre_toile::ui::menu::CtxScope>,
    /// Toile active tool (`toile-tools`): the shared source of truth for the DOM
    /// tool palette and the bare-key tool chords. The canvas view reads it each
    /// frame and applies it. Tool selection is UI-only, canvas-local state.
    pub(super) toile_active_tool: RwSignal<ambre_toile::ui::Tool>,
    /// Toile canvas cursor (`toile-tools`). The view publishes the
    /// position-dependent CSS cursor: directional resize on a selection edge /
    /// corner, grab on the rotate handle, `grabbing` while moving. `None` falls
    /// back to the tool's base `cursor_css`. Read by the chrome's cursor `Effect`.
    pub(super) toile_cursor: RwSignal<Option<ambre_toile::ui::palette::CanvasCursor>>,
    /// Toile style-inspector model (`toile-styles`): the selection's common
    /// `ElementStyle` + mixed-field mask, published by the canvas view. The DOM
    /// inspector reads it to render values and mixed-state. `None` hides it.
    pub(super) toile_style_model: RwSignal<Option<toile_chrome::StyleModel>>,
    /// Whole-style edit the inspector emits back (`toile-styles`): the
    /// canvas view drains it into one `RestyleElements` over the live selection.
    pub(super) toile_restyle: RwSignal<Option<ambre_toile::message::ElementStyle>>,
    /// A write of the Toile position section.
    pub(super) toile_place: RwSignal<Option<ambre_toile::ui::panel::PlaceEdit>>,
    /// The snap of the board and the grid of this user, published by the view.
    pub(super) toile_board: RwSignal<ambre_toile::ui::grid::BoardLook>,
    /// Floating selection toolbar placement + flags (`toile-styles`),
    /// republished every frame by the canvas view so the bar tracks pan/zoom;
    /// `None` hides it.
    pub(super) toile_float_bar: RwSignal<Option<toile_chrome::FloatBar>>,
    /// Single-field style edit the floating bar emits back (`toile-styles`).
    /// The canvas view applies it on top of the live common style as one
    /// `RestyleElements` over the selection.
    pub(super) toile_quick_style: RwSignal<Option<toile_chrome::StyleEdit>>,
    /// What the floating surfaces of the shell cover of the canvas, as each
    /// one measures itself (`CHROME-171`). The board's view reads it when a
    /// fit lands (`ZOOM-011`).
    pub(super) shell_cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The comments panel's signals (`toile-comments`): the canvas view writes
    /// the list, the open thread and the drop composer. It drains the intents
    /// the panel and the composer emit. The panel holds nothing of its own
    /// (`TOILE-UI-023`).
    pub(super) toile_comments: toile_chrome::CommentSignals,
    /// The deck panel's signals (`toile-presentation`): the canvas view writes
    /// the board's frames and drains the panel's intents. The panel holds no
    /// order of its own.
    pub(super) toile_deck: toile_chrome::DeckSignals,
    /// A file the shell read for the board (`toile-import-export`): a drop on
    /// the canvas or a pick from the File menu. The canvas view drains it and
    /// lands it at the drop point (`TOILE-IO-023`).
    pub(super) toile_dropped_file: RwSignal<Option<toile_chrome::DroppedFile>>,
    /// The embed the shell's address dialog / document picker resolved, awaiting
    /// the view that will land it on the board (`toile-embeds`).
    pub(super) toile_placed_embed: RwSignal<Option<toile_chrome::PlacedEmbed>>,
    /// A link edit the shell's chooser produced, drained by the canvas view and
    /// applied to its single selection as one `SetLink` (`toile-links`).
    pub(super) toile_set_link: RwSignal<Option<toile_chrome::LinkEdit>>,
    /// A followed link the board handed back because only the shell can perform
    /// it: a sandboxed tab, or another document (`TOILE-065`, `TOILE-114`).
    pub(super) toile_followed_link: RwSignal<Option<toile_chrome::ShellNav>>,
    /// Status-bar selection aggregates (`trame-status-bar`); `None` on a single
    /// cell. Set by the switchboard on `TrameEvent::SelectionStats`, cleared
    /// by the canvas view on a single-cell selection.
    pub(super) sel_stats: RwSignal<Option<trame_chrome::SelStats>>,
    /// The workbook's locale and the reader's half, set by the switchboard
    /// on `TrameEvent::LocaleState` (`LOCALE-021`, `LOCALE-022`).
    pub(super) trame_locale: RwSignal<Option<ambre_trame::ui::locale::LocaleView>>,
    /// Toile status-bar selection aggregates (toile-status-bar): element count +
    /// combined world bounds; `None` on an empty selection. Set by the switchboard on `ToileEvent::SelectionStats`.
    pub(super) sel_stats_toile: RwSignal<Option<toile_chrome::SelStats>>,
    /// Status-bar perf snapshot (fps + frame timings), pumped from the canvas
    /// view's `PerfPublisher` by the switchboard (~2 Hz).
    pub(super) perf_snap: RwSignal<ambre_canvas::PerfSnapshot>,
    /// Grid zoom factor (`1.0` = 100%, `trame-status-bar`): the status-bar menu
    /// writes it, the canvas view polls it each frame. Local view state, not synced.
    pub(super) zoom: RwSignal<Scale<Doc, View>>,
    /// The separators and the header strips of the grid (`CHROME-276`). The
    /// two toggles of the status bar write it, and the canvas view polls it
    /// each frame. Local view state, not synced.
    pub(super) grid_look: RwSignal<ambre_trame::ui::grid::GridLook>,
    /// Board zoom factor (`1.0` = 100%, `toile-status-bar`): the Toile twin of
    /// `zoom`, a scale of board units. Local view state, not synced.
    pub(super) board_zoom: RwSignal<Scale<Board, View>>,
    /// Right-click context-menu scope (`trame-context-menu`): the view sets it
    /// (cell vs header) before the DOM menu opens; the shell derives the layout.
    pub(super) ctx_scope: RwSignal<trame_chrome::MenuScope>,
    /// Whether the active sheet currently has a shared filter (`trame-shared-filter`):
    /// published by the Trame view on `TrameEvent::FilterApplied`/`FilterCleared`.
    /// Drives the context menu's dynamic filter entry (Filter by column XOR Remove filter).
    pub(super) filter_active: RwSignal<trame_chrome::SheetFilter>,
    /// Multi-column sort dialog open state (`trame-sort`); `None` = closed.
    pub(super) sort_dialog: RwSignal<Option<trame_chrome::SortDialogState>>,
    /// Sheet-tab strip model (`trame-sheets`), in display order.
    /// Mirrored from `TrameEvent::SheetList` by the switchboard; drives the
    /// DOM `SheetTabs` slot (the tabs no longer live on the canvas).
    pub(super) sheets: RwSignal<Vec<SheetTab>>,
    /// Active sheet id, published by the Trame view on `TrameEvent::SheetList`.
    pub(super) active_sheet: RwSignal<Id<Sheet>>,
    /// Chrome status indicator (`-chrome.md` 2.G): drives the header sync label
    /// and the document-loading overlay. Set by the switchboard on
    /// `UiEvent::DocumentReady` / `ConnectionStatus`, and by the route poll on a
    /// document switch (which arms `hydrating`).
    pub(super) chrome_status: RwSignal<ChromeStatus>,
    /// The command path: the booted application's handler, and what the shell
    /// performs of its answers (`ARCH-018`).
    pub(super) commands: shell::CommandPath,
    /// Toile's three choosers: a web embed, a document embed, a link.
    pub(super) toile_dialogs: toile_chrome::ToileDialogs,
    /// Trame's panels' state, and the commands their intents become.
    pub(super) trame_relay: trame_chrome::TrameRelay,
    /// Toile's panels' state, and the commands their intents become.
    pub(super) toile_relay: toile_chrome::ToileRelay,
    /// Murmure's pane and sidebar, and the commands its events call for.
    pub(super) murmure_relay: ambre_murmure::chrome::MurmureRelay,
}
