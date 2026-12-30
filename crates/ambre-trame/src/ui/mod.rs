// ambre-trame/src/ui/mod.rs
// ============================================================================
// Trame UI layer -- UI Thread side.
//
//   commands -- the command registry: one description per affordance, the
//               context-menu layouts, and the StaticKey<Commands> -> AppCommand mapping.
//   grid     -- virtual-scroll navigation state (TrameUiState).
//   renderer -- DrawSurface rendering of the grid (draw_cells / draw_overlay).
//   view     -- TrameView, an `AppView::Trame` variant driven by the launcher's FrameHost.
//
// The shared IPC types live in `ambre-bus` (re-exported from the crate root);
// the grid dimensions live in the crate root (`crate::TOTAL_ROWS` / `TOTAL_COLS`).
// ============================================================================

/// The jumps to the edge of a block of filled cells, and their chords.
pub mod block_jumps;
/// The dropdown of a list cell: closed, asked, or shown with its values.
pub mod cell_list;
/// The commands of a chart, by the place that shows them.
pub mod chart_commands;
/// What the panel shows of the selected chart.
pub mod chart_panel;
/// The cells a chart reads, as the user types them.
pub mod chart_range_form_state;
/// The sections of the panel over a selected chart, and their controls.
pub mod chart_sections;
/// The cells of the collaborators, and the name that stands over each for a moment.
pub(crate) mod colleagues;
/// The command registry: one description per affordance, and the context menus.
pub mod commands;
/// The form state of the correction of a reply.
pub mod comment_edit_form_state;
/// What the comments section of the context panel shows and asks.
pub mod comments;
/// What helps a user type a formula: the functions, then the arguments.
pub mod completion;
/// The form state of the conditional formats of the context panel.
pub mod cond_format_form_state;
/// What the context panel shows of the data rules and the filter views.
pub mod data_forms;
/// What the context panel shows of the data rules, pure for the host tier.
pub mod data_tools;
/// The form state of the shared filter popover.
pub mod filter_form_state;
/// The charts and the pictures over the cells, as the view holds them.
pub mod floating;
/// The references of the formula being edited, and their colours.
pub mod formula_refs;
/// The functions a formula can call, as a user reads them.
pub mod functions;
/// The grid state of the UI thread: selection, scroll and viewport cache.
pub mod grid;
/// What the chrome says about the locale a reader sees and types in.
pub mod locale;
/// The context menus of a sheet.
pub mod menu_layout;
/// The state of the name box of the formula bar.
pub mod name_box_form_state;
/// The form state of the names section of the context panel.
pub mod name_form_state;
/// What the view knows of the defined names.
pub mod names;
/// The form state of the number pattern the user types.
pub mod number_pattern_form_state;
/// What the context panel of the sheet shows.
pub mod panel;
/// The panel, the menu and the bar over the selected picture.
pub mod picture_panel;
/// The form state of the pivot table section of the context panel.
pub mod pivot_form_state;
/// What the pivot table section of the context panel says.
pub mod pivot_words;
/// The form state of the protection section of the context panel.
pub mod protection_form_state;
/// What the view says of the protected ranges.
pub mod protections;
/// The renderer of the grid on the screen, in a cells layer and an overlay.
pub mod renderer;
/// The form state of the multi-column sort dialog.
pub mod sort_form_state;
/// The form of the duplicate rows and of the split of a text.
pub mod tidy_form_state;
/// What an open tool shows over the cells.
pub mod tidy_preview;
/// The range a person types in a field.
pub mod typed_range;
/// The form state of the validation section of the context panel.
pub mod validation_form_state;
/// The view of a sheet, which the launcher's frame host drives.
pub mod view;
/// The form state of the filter views of the context panel.
pub mod view_form_state;
/// Why a command cannot run on the selection as it stands.
pub mod why_off;

pub use grid::TrameUiState;
#[cfg(target_arch = "wasm32")]
pub use view::TrameSignals;
pub use view::{DroppedPictures, TrameView, TrameWiring};
