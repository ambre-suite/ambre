// ambre-commands/src/lib.rs
// ============================================================================
// Shared command registry for the Ambre UI thread.
//
// Menus, toolbar buttons, keyboard shortcuts, context menus and the command
// palette are all *views* of one registry of `Command`s. This keeps the chrome
// tractable across 5 apps x ~200 commands (ambre-spec-commands.md).
//
// Layering: a `Command` here, named by an `ambre_core::StaticKey<Commands>`,
// is a UI *affordance*. It is distinct
// from the `AppCommand`/`LogicCommand` IPC payloads in `ambre-bus`: invoking a
// `Command` *produces* a `LogicCommand`. This crate never knows about IPC, the
// renderer, or Leptos -- it is the leaf of the UI-thread crate graph.
// ============================================================================

/// The reader of the catalogue of words, which the build script includes.
#[cfg(test)]
mod catalogue;
/// A command of the registry, its runtime state and the checks of a table.
mod command;
/// The title that counts what a command would act on.
mod counted;
/// The words of a failure, in the interface language.
pub mod failure;
/// The File menu and its check against a command table.
mod file_menu;
/// The words of an import or an export, in the interface language.
pub mod interop;
/// A key, its modifiers and the chord they make.
mod keybinding;
/// The chords of a registry: [`Keymap`].
mod keymap;
/// The interface language of the page and the words of a label.
mod locale;
/// The modes of a selection and of a clipboard write.
mod mode;
/// The options an export asks before it writes its file (`CHROME-303`).
pub mod options;
/// What a bar or a menu reaches, and its checks.
mod reach;
/// The clipboard identities and the chords every application shares.
pub mod shared;
/// What a chord does in a text under edit, on the keyboard of the machine.
mod text_chord;

pub use command::{
    CallVerb, Chip, Command, CommandDescription, CommandSource, CommandState, CommandTitle, Home,
    Listing, RegionName, TableDefect, Trigger, find, subject_home, table_defects,
};
pub use counted::CountedTitle;
pub use file_menu::{
    ExportGlyph, ExportGroups, ExportRow, FileMenu, FileMenuDefect, file_menu_defects,
};
pub use keybinding::{
    FunctionKey, Key, KeyBinding, KeyChar, KeyState, ModifierFold, ModifierKeys, TwoStepChord,
};
pub use keymap::{Armed, Bindings, KeyPress, Keymap, Runs};
pub use locale::{
    Found, Locale, PluralForm, PluralWords, Quantity, TitleWords, fill, french, french_plural,
    show_locale, shown, shown_locale,
};
pub use mode::{CellsPart, ClipboardWrite, PasteForm, SelectionMode};
pub use reach::{
    MENU_CLIPBOARD, Property, Reach, ReachDefect, Reading, bar_defects, find_property, menu_defects,
};
pub use text_chord::{Keyboard, TextChord, TextReach, set_keyboard, text_chord};

/// The unit tests of this module.
#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
