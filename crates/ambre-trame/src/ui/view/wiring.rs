//! The chrome signals and the wiring a sheet view shares with the shell.

use crate::message::{TrameCommand, TrameEvent};
#[cfg(target_arch = "wasm32")]
use crate::render::FormulaAction;
use ambre_bus::{Feed, Port};
use ambre_canvas::{
    AnchorPublisher, BusyPublisher, FilterOpenPublisher, ListOpenPublisher, PerfPublisher,
    TextInput, ThemeControl,
};
#[cfg(target_arch = "wasm32")]
use ambre_core::id::Id;
use ambre_draw::Clock;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::RwSignal;

/// The chrome signals a sheet view shares with the shell. The shell reads
/// what the view publishes and writes back what the user asks for. ambre-app
/// creates each signal once and hands the same set to the shell and the view.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy)]
pub struct TrameSignals {
    /// The reference of the selection, shown in the name box of the formula
    /// bar: the range, such as `B2:D5`, or the active cell alone
    /// (`TRAME-UI-091`).
    pub formula_ref: RwSignal<String>,
    /// The reference of the whole selection, such as `B2:D5`, which the
    /// header of the context panel shows.
    pub selection_ref: RwSignal<crate::ui::panel::PanelSelection>,
    /// Where the range bar sits over a selection of two cells or more, in
    /// view pixels. `None` hides the bar (`CHROME-246`).
    pub range_bar: RwSignal<Option<crate::ui::panel::RangeBarAnchor>>,
    /// The chart or the picture the user selected, which the context panel
    /// shows.
    pub object: RwSignal<Option<crate::ui::picture_panel::ObjectPanel>>,
    /// The page setup and the frozen pane of the active sheet, which the
    /// context panel shows. `None` before the first sheet list.
    pub sheet_setup: RwSignal<Option<crate::ui::panel::ActiveSheet>>,
    /// The text of the formula bar.
    pub formula_text: RwSignal<String>,
    /// What the formula bar asks the view to do.
    pub formula_action: RwSignal<Option<FormulaAction>>,
    /// What the open session holds: the bar colours the references of a
    /// formula, and a phone shows the bar while a cell is edited.
    pub live_edit: RwSignal<crate::ui::completion::LiveEdit>,
    /// The aggregates of the selection.
    pub sel_stats: RwSignal<Option<crate::chrome::SelStats>>,
    /// The scope of a right-click, read by the context menu.
    pub ctx_scope: RwSignal<crate::ui::grid::MenuScope>,
    /// The grid zoom the status bar selects.
    pub zoom: RwSignal<ambre_core::Scale<ambre_core::Doc, ambre_core::View>>,
    /// The separators and the header strips the status bar shows or hides.
    pub look: RwSignal<crate::ui::grid::GridLook>,
    /// The active sheet.
    pub active_sheet: RwSignal<Id<ambre_core::id::Sheet>>,
    /// Whether a filter is active on the sheet.
    pub filter_active: RwSignal<crate::chrome::SheetFilter>,
    /// What the commands of the sheet depend on, which says why one is off
    /// (`CHROME-727`).
    pub place: RwSignal<crate::ui::why_off::Place>,
    /// The find counters.
    pub find: ambre_chrome::FindPort,
    /// A command the view performs itself, set by the command handler.
    pub view_cmd: RwSignal<Option<ambre_core::StaticKey<ambre_core::Commands>>>,
    /// The pictures the user dropped on the grid, which the view takes once.
    pub dropped: RwSignal<Option<super::DroppedPictures>>,
    /// What the shell's floating surfaces cover, as each one measures
    /// itself. A zoom to the selection reads it (`ZOOM-011`).
    pub cover: RwSignal<ambre_client_core::cover::Cover>,
    /// The address of a followed link, which the shell opens through the
    /// host and clears (`TRAME-UI-217`).
    pub followed: RwSignal<Option<ambre_core::LinkUrl>>,
}

/// The wiring of a sheet view: its channels to the Logic thread, its text
/// pipe, its publishers, its clock and its chrome signals. ambre-app builds
/// the parts and fills one per view.
pub struct TrameWiring {
    /// The queue to the Logic thread. The view moves it into its outbox,
    /// its one way to write (`BUS-011`).
    pub to_logic: Port<TrameCommand>,
    /// The queue from the Logic thread.
    pub from_logic: Feed<TrameEvent>,
    /// The shared text pipe.
    pub text_input: TextInput,
    /// When embedded as a `doc_embed` child (`toile-embeds`), the child view
    /// must not grab the shared text pipe on construction. The top-level
    /// document owns the caret until the user clicks into the embed. A
    /// top-level view passes `Standalone` and focuses immediately.
    pub embedding: ambre_canvas::Embedding,
    /// The screen position of the active cell.
    pub anchor: AnchorPublisher,
    /// The per-frame perf snapshot.
    pub perf_pub: PerfPublisher,
    /// The level a full outbox raises.
    pub busy_pub: BusyPublisher,
    /// The intent an in-canvas filter button raises.
    pub filter_open: FilterOpenPublisher,
    /// The intent the arrow of a list cell raises.
    pub list_open: ListOpenPublisher,
    /// The active theme.
    pub theme_ctl: ThemeControl,
    /// The clock the view reads time from: the page's on screen, a test's
    /// natively.
    pub clock: Box<dyn Clock>,
    /// The chrome signals the view shares with the shell.
    #[cfg(target_arch = "wasm32")]
    pub signals: TrameSignals,
}
