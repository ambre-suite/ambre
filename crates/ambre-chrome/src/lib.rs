// ambre-chrome/src/lib.rs
// ============================================================================
// Shared, app-agnostic Leptos chrome toolkit (ambre-spec-chrome.md).
//
// This crate owns the chrome components reused across every Ambre app:
// AppShell, command palette, menus/context menus, dialogs, toolbars, toasts,
// sidebar, status bar. Each is a *view* over the command registry from
// `ambre-commands`. App-SPECIFIC chrome (Trame's formula bar, a cell-format
// dialog) lives in the app crate and is built on top of this toolkit.
//
// The toolkit never reaches across the canvas/DOM boundary: it invokes
// `StaticKey<Commands>`s and reflects state via Leptos signals (ambre-spec-ui.md). It
// depends on no app crate (dependency inversion, symmetric to `AppView`).
// ============================================================================

// Re-export the registry so app/chrome code has a single `ambre_chrome`-rooted
// path to command types when convenient.
pub use ambre_commands as commands;

/// What the page offers a user who may only read its document.
mod access;
/// The button system of the context panel, shared by the apps.
mod actions;
/// The CSS-grid shell: header, command bar, status bar, canvas.
mod app_shell;
/// A user's initials on their identity colour.
mod avatar;
/// The cell controls Prose and Trame share: borders, alignments, the edit.
pub mod cell;
/// The colour control: a toolbar button that opens a popover of swatches.
mod color;
/// The command-state store and the keybinding manager.
mod command;
/// A name composed for display, which converts to no `String`.
mod composed;
/// The canvas right-click menu, drawn in the DOM.
mod context_menu;
/// The one frame of the context panel: sections, rail, dock.
mod context_panel;
/// The control primitives of the visual system, none generic.
mod controls;
/// Each floating surface measures what it covers of the canvas (`CHROME-171`).
pub mod cover;
/// The creation bar, one bar of what a page can add.
mod creation;
/// An entry of the creation bar that opens a menu of commands.
mod creation_menu;
/// A day as a person reads it.
mod day;
/// A debouncer that coalesces a burst of edits into one action.
mod debounce;
/// The native `<dialog>` modal, which suspends the frame loop.
mod dialog;
/// The find panel of the three applications.
mod find;
/// The font-family picker.
mod font;
/// The keyed list of the suite, in place of the `For` of leptos.
mod for_each;
/// The text-format controls Trame cells and Toile elements share.
mod format;
/// The test page of every primitive in each state.
#[cfg(feature = "gallery")]
mod gallery;
/// The macro that writes a local glyph in the stroke of the Lucide set.
#[doc(hidden)]
pub mod glyph;
/// What an application hands the shell for its commands.
mod handler;
/// The pieces of the shared header.
mod header;
/// The one call a debouncer holds, on its timer and on the next press.
#[cfg(target_arch = "wasm32")]
mod held_call;
/// The scan of the shell stylesheet for a control a hover alone reveals.
#[cfg(test)]
mod hover_scan;
/// The on-screen keyboard of a phone, as the visual viewport reports it.
pub mod keyboard;
/// The typed widgets a panel section is written from.
mod kit;
/// The interface language of the page.
mod language;
/// The key map every menu shares, and two-state ARIA values.
mod menu;
/// The options dialog of an export.
mod options_dialog;
/// The command palette: every declared command, filtered.
mod palette;
/// The passphrase prompt of a sealed `.ambre` file.
mod passphrase;
/// The phone surfaces of Prose, Trame and Toile.
mod phone;
/// What every popover of a panel shares: dismissal, focus, the list arrow.
mod popover;
/// The keybinding presentation: the `<Kbd>` component.
mod shortcut;
/// The conditional view of the suite, in place of the `Show` of leptos.
mod show;
/// The building blocks of the status bar.
mod status;
/// The tooltip of an icon.
mod tip;
/// Toasts: transient notifications in an ARIA live region.
mod toast;
/// The key of a keyboard event, unless an input method took it.
mod typed_key;

pub use access::{IsCurrent, PageAccess, WhyReads, WriterOnly, Writing};
pub use actions::{
    ACTION_CLASS, ACTION_FLOW_CLASS, ActionButton, ActionFace, ActionFlow, ActionGroup, IconOf,
    JOINED_CLASS, JoinedGroup,
};
pub use ambre_commands::CallVerb;
pub use app_shell::{
    AppShell, CanvasCell, CanvasOverlay, ContentBar, ContextRegion, FormulaBar, Header, Panel,
    RowShown, ShellRegion, ShellRows, Sidebar, StatusBar, Tabs, Toolbar,
};
pub use avatar::{
    Avatar, AvatarBook, HeldPicture, NotAPictureSource, PictureSource, avatar_face, avatar_initials,
};
pub use color::{
    AlphaEdit, ColorPopover, ColourFace, InlineColour, PickedColour, SwatchSet, place_on_open,
    place_popover, popover_behaviour,
};
pub use command::{Availability, CommandStates, Toggle, keybinding_from_event};
pub use composed::ComposedName;
pub use context_menu::{ContextMenu, ItemRow, MenuEntry, MenuItem, MenuNote, RowWeight};
pub use context_panel::{
    ContextPanel, DockSide, Fold, PanelContent, PanelPrefs, PanelSection, PanelWidth, PhoneSheet,
    SectionHead, on_panel_asked, show_panel, show_section,
};
pub use controls::{
    ChoiceLook, ChoiceRow, ChoiceView, ColorSwatch, ControlSize, IconButton, IconLook, Readout,
    SegmentBar, Select, Slider, Stepper, Switch, TabStop,
};
pub use creation::{CreationBar, CreationSlot, creation_entries};
pub use creation_menu::CreationMenu;
pub use day::{day_of, day_title, hour_of, moment_of};
pub use debounce::{DRAG_DEBOUNCE, Debouncer};
pub use dialog::{ConfirmDialog, Dialog, Dismissal, ModalHold};
pub use find::{
    FindAsk, FindMode, FindMsg, FindPanel, FindPort, FindPosition, FindRules, FindState, FindTerms,
    FindToggle, FindWalk, ReplaceReach, SearchOn,
};
pub use font::{FONT_FAMILIES, FamilyChoice, FontPicker};
pub use for_each::For;
pub use format::{
    BarSides, FONT_SIZES, FORMAT_BAR_LIFT, FontSizeSelect, FormatBar, FormatControl, FormatToggle,
    Pressed, size_label,
};
#[cfg(feature = "gallery")]
pub use gallery::Gallery;
pub use handler::{CommandHandler, FileAccept, FilePick, KeyRoute, KeyTarget, ShellAction};
pub use header::{
    CommandSearch, HeaderMenu, HistoryButtons, HistoryReach, MenuRequest, PrimaryButton,
    SEARCH_LABEL, Selection, show_export, take_export_request,
};
pub use kit::{
    Choice, ColourField, ColourLayout, CommandButton, Field, FieldLength, FontField, Labelled,
    LengthField, LengthUnit, Row, Segmented, SegmentedRow, SelectField, Step, mixed_word,
    native_controls, reach_markers, repeated_title, unreached_controls,
};
pub use language::{
    LanguageChoice, LanguageName, endonym, interface_locale, language, set_language, stored_tag,
};
pub use menu::{
    Checked, MenuKey, MenuRow, Openness, Selected, focus_first_item, initial, menu_key,
    on_menu_keydown,
};
pub use options_dialog::OptionsDialog;
pub use palette::{
    CommandPalette, PaletteEntry, PaletteKey, PaletteRow, ShellRow, filter as filter_commands,
    matches as command_matches, rows as palette_rows,
};
pub use passphrase::{
    PassphraseDialog, PassphraseIntent, PassphraseRefusal, vet as vet_passphrase,
};
pub use phone::{PhoneInsert, PinchZoom, QuickEntry, QuickSheet};
pub use popover::{PREVIEW_LIST_CLASS, close_outside, focus_on_open, list_arrow};
pub use shortcut::Kbd;
pub use show::Show;
pub use status::{Build, PerfChip, PerfDetail, StatusLabel, ViewToggle, ZoomChip, ZoomFoot};
pub use tip::{CommandTip, CountedTitleOf, untipped_icons};
pub use toast::{RaisedToast, ToastAction, ToastHost, ToastKind, ToastVoice, Toasts};
pub use typed_key::{enter_submits, typed_key};
