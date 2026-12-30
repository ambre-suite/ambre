// ambre-trame/src/chrome/mod.rs
// ============================================================================
// Trame-SPECIFIC chrome (ambre-spec-architecture.md: per-app chrome lives in the
// app crate, NOT the launcher). Built on the app-agnostic `ambre-chrome` toolkit,
// this module owns everything the launcher used to hard-code about Trame:
//
//   - the format `StaticKey<Commands>`s (Bold/Italic) and their keybindings;
//   - the StaticKey<Commands> -> `AppCommand` mapping (UI affordance -> IPC payload);
//   - the inbound `UiEvent` -> command-store mirror (authoritative toggle state);
//   - the toolbar markup and the status label.
//
// The launcher (`ambre-app`) stays app-agnostic. It owns the generic AppShell,
// the `CommandStates` store, and the switchboard. It reaches into this module
// for the Trame pieces (`COMMANDS`, `bind_keys`, `TrameHandler`,
// `mirror_event`, the context panel sections, ...).
//
// Wasm-only, like the rest of the chrome stack (leptos CSR + DOM).
//
// Split across submodules (all part of the same flat `chrome::` API via the
// re-exports below, so call sites name `chrome::trame_panel`, `chrome::BOLD`, ...):
//   - `commands`    : command ids, keymap, dispatch, inbound-event mirroring;
//   - `handler`     : what each command means, for the shell (`ARCH-018`);
//   - `style`       : `Toggles` / `StyleState` and the style-event mirror;
//   - `panel`       : the sheet's sections of the context panel;
//   - `popovers`    : the borders / colour / filter popovers;
//   - `range_bar`   : the format bar over a range;
//   - `formula_bar` : the editable formula bar;
//   - `color`       : shared hex/theme colour helpers (module-private).
// ============================================================================

/// The dropdown of a list cell, under the cell or as a phone sheet.
mod cell_list;
/// The bar above the selected chart.
mod chart_bar;
/// The sections of the panel over a selected chart.
mod chart_panel;
/// The themed colour defaults of the formatting controls.
mod color;
/// The chrome half of the command surface: ids, keymap, dispatch, event mirror.
mod commands;
/// The comments section of the context panel.
mod comments;
/// The conditional formats section of the panel.
mod cond_format_panel;
/// The data sections of the panel: validation, the "+" row and the filter views.
mod data_panel;
/// The find and replace panel.
mod find;
/// The buttons that end a form of the panel.
mod form_actions;
/// The formula bar: the name box, the `fx` mark and the editable input.
mod formula_bar;
/// The functions and the arguments shown under the formula bar.
mod formula_help;
/// What each command of the sheet means, for the shell (`ARCH-018`).
mod handler;
/// The icon asset of each icon handle a command declares.
mod icons;
/// The box on the left of the formula bar.
mod name_box;
/// The names section of the panel.
mod names_panel;
/// The number pattern of the panel.
mod number_pattern_panel;
/// The sections of the context panel of the sheet.
mod panel;
/// The groups of the rows and columns section of the panel, each a caption over its buttons.
mod panel_axis;
/// What one edit of a shared cell control does to the sheet.
mod panel_cell;
/// The link field of the format section of the panel.
mod panel_link;
/// The number format and the fill the panel and the range bar share.
mod panel_style;
/// The section over a selected picture.
mod picture_panel;
/// The pivot table section of the panel.
mod pivot_panel;
/// The borders, colour and filter popovers.
mod popovers;
/// The protection section of the panel.
mod protection_panel;
/// The format bar over a range.
mod range_bar;
/// What the chrome learns from the events, and what its panels ask of the view.
mod relay;
/// The sheet-tab strip.
mod sheet_tabs;
/// The multi-column sort dialog.
mod sort_dialog;
/// The status bar under the grid.
mod status;
/// The reactive style state the toolbars read.
mod style;
/// The sections of the duplicate rows and of the split of a text.
mod tidy_panel;
/// The bar of an open filter view, above the grid.
mod view_bar;
/// The filter views section of the panel.
mod views_panel;

pub use cell_list::CellListPopover;
pub use chart_bar::ChartBar;
pub use commands::{
    ADD_SHEET, BOLD, CLEAR_FILTER, COMMANDS, COPY, CUT, CtxScope, DELETE_COLS, DELETE_ROWS,
    DOC_TYPE, EXPORT_CSV, FILE_MENU, FILTER_COLUMN, FIND, FIT_WINDOW, GROUPING, IMPORT, IMPORT_CSV,
    INSERT_COL_LEFT, INSERT_COL_RIGHT, INSERT_FUNCTION, INSERT_ROW_ABOVE, INSERT_ROW_BELOW, ITALIC,
    MERGE, MERGE_ACROSS, MERGE_DOWN, MenuLink, MenuScope, OPEN_LINK, PALETTE, PASTE, PASTE_PLAIN,
    REDO, REMOVE_LINK, REPLACE, SAVE_FILE, SAVE_SEALED_FILE, SORT_RANGE_ASC, SORT_RANGE_DESC,
    SORT_RANGE_MULTI, SORT_SHEET_ASC, SORT_SHEET_DESC, UNDO, UNMERGE, ZOOM_TO_SELECTION, bind_keys,
    command_to_app, context_entries, context_entries_for, init_command_states, mirror_event,
    new_doc_label, notify_event, status_label,
};
pub use cond_format_panel::cond_formats_section;
pub use data_panel::DataSignals;
pub use find::find_port;
pub use formula_bar::FormulaBar;
pub(crate) use formula_bar::held_bytes;
pub use handler::{TrameHandler, drop_command};
pub use icons::{Reads, icon_of, page_access};
pub use name_box::NameBox;
pub use names_panel::names_section;
pub use panel::{TramePanelSignals, trame_panel};
pub use panel_cell::{CellAction, cell_action};
pub use popovers::{FilterPopover, FilterPopoverState, SheetFilter};
pub use protection_panel::protection_section;
pub use range_bar::{RangeBar, quick_entries, selection_held};
pub use relay::{TrameIntent, TrameRelay};
pub use sheet_tabs::{ReorderSheet, SheetTabs};
pub use sort_dialog::{SortApply, SortDialog, SortDialogState};
pub use status::{SelStats, StatusBar};
pub use style::{StyleState, Toggles, apply_style_event};
pub use view_bar::FilterViewBar;
