// ambre-app/src/shell/mod.rs
// ============================================================================
// Leptos shell. `mount_shell` creates all reactive state inside the mount owner,
// pulling `!Send` handles back out via slots, and mounts the `<Router>`.
// `AppRoot` is the single root view: persistent chrome, canvas and landing
// overlay. The document binding is driven outside this tree by the per-frame
// route poll in `main`.
// ============================================================================

use super::*;
use ambre_core::id::Id;

// AppRoot lives in a sibling submodule; it reaches the launcher imports and
// `Wiring` via `use super::super::*`.
/// The single root view: persistent chrome, canvas, landing overlay.
mod app_root;
/// The call controls of a Murmure channel header.
mod call_bar;
/// The shell's half of the command path.
mod commands;
/// The controls of the composer of a channel.
mod composer_bar;
/// The deletion of the account: its section of the settings, and its dialog.
mod deletion_dialog;
/// The question before the user leaves a document, a space or a channel.
mod departure;
/// The signed-in devices, a section of the settings dialog.
mod devices_section;
/// The faces a test measures the chrome in.
#[cfg(test)]
#[path = "faces_tests.rs"]
mod faces;
/// The files dropped where no application takes them.
pub(crate) mod file_drop;
/// The browser-tier tests of the find panel of a sheet and of a board.
#[cfg(test)]
#[path = "find_panel_tests.rs"]
mod find_panel;
/// The rows the two header menus take from the command tables.
mod header;
/// What a walk reads of the elements a change must keep.
#[cfg(test)]
#[path = "kept_tests.rs"]
mod kept;
/// What a walk reads of the look of each screen.
#[cfg(test)]
#[path = "look_tests.rs"]
mod look;
/// The mount of the shell and the wiring it takes.
mod mount;
/// Murmure as its page mounts it, for the walk over its controls.
#[cfg(test)]
#[path = "murmure_page_tests.rs"]
mod murmure_page;
/// The browser-tier tests of the Murmure shell at a set width.
#[cfg(test)]
#[path = "murmure_regions_tests.rs"]
mod murmure_regions;
/// The walk over every control of Murmure.
#[cfg(test)]
#[path = "murmure_walk_tests.rs"]
mod murmure_walk;
/// The browser-tier tests of the shell stylesheet at a set width.
#[cfg(test)]
#[path = "narrow_tests.rs"]
mod narrow;
/// The browser-tier test that the page and its fetches send no referrer.
#[cfg(test)]
#[path = "no_referrer_tests.rs"]
mod no_referrer;
/// The shell around a document, for the tests of what a user reaches.
#[cfg(test)]
#[path = "page_tests.rs"]
mod page;
/// The view state of the context panel, kept on this device.
mod panel;
/// The row, the button and the line the account settings share.
mod parts;
/// The dialog that shares a document and names the people of a space.
mod people;
/// The browser-tier tests of the phone sheets of Prose, Trame and Toile.
#[cfg(test)]
#[path = "phone_sheets_tests.rs"]
mod phone_sheets;
/// The browser-tier tests of the headers and footers of a text document.
#[cfg(test)]
#[path = "prose_band_tests.rs"]
mod prose_band;
/// The browser-tier tests of the case of the letters.
#[cfg(test)]
#[path = "prose_case_tests.rs"]
mod prose_case;
/// The browser-tier tests of the language of a code block.
#[cfg(test)]
#[path = "prose_code_tests.rs"]
mod prose_code;
/// The browser-tier tests of the table of contents of a text document.
#[cfg(test)]
#[path = "prose_contents_tests.rs"]
mod prose_contents;
/// The browser-tier tests of each entry of a text document, from its press.
#[cfg(test)]
#[path = "prose_entries_tests.rs"]
mod prose_entries;
/// The files dropped on the page of a text document.
mod prose_file_drop;
/// The browser-tier tests of the find panel of a text document.
#[cfg(test)]
#[path = "prose_find_tests.rs"]
mod prose_find;
/// The browser-tier tests of what the lists and the panel of Prose keep in view.
#[cfg(test)]
#[path = "prose_fit_tests.rs"]
mod prose_fit;
/// The browser-tier tests of the handle beside a block.
#[cfg(test)]
#[path = "prose_handle_tests.rs"]
mod prose_handle;
/// The browser-tier tests of the headings list of Prose.
#[cfg(test)]
#[path = "prose_headings_tests.rs"]
mod prose_headings;
/// The browser-tier tests of a mark pressed with no letter selected.
#[cfg(test)]
#[path = "prose_held_tests.rs"]
mod prose_held;
/// The browser-tier tests of what the panel reads of a style.
#[cfg(test)]
#[path = "prose_look_tests.rs"]
mod prose_look;
/// The browser-tier tests of the blocks a user moves.
#[cfg(test)]
#[path = "prose_move_tests.rs"]
mod prose_move;
/// The browser-tier tests of the footnotes of a text document.
#[cfg(test)]
#[path = "prose_note_tests.rs"]
mod prose_note;
/// The commands of a text document that cannot run where the caret is.
#[cfg(test)]
#[path = "prose_off_tests.rs"]
mod prose_off;
/// A text document as its page mounts it, for the tests of its entries.
#[cfg(test)]
#[path = "prose_page_tests.rs"]
mod prose_page;
/// The browser-tier tests of the settings of a paragraph.
#[cfg(test)]
#[path = "prose_paragraph_tests.rs"]
mod prose_paragraph;
/// The browser-tier tests of the Prose page on a phone.
#[cfg(test)]
#[path = "prose_phone_tests.rs"]
mod prose_phone;
/// The browser-tier tests of the selected picture of a text document.
#[cfg(test)]
#[path = "prose_picture_tests.rs"]
mod prose_picture;
/// The browser-tier tests of the picker of a cross reference.
#[cfg(test)]
#[path = "prose_ref_tests.rs"]
mod prose_ref;
/// The browser-tier tests of the review of a text document.
#[cfg(test)]
#[path = "prose_review_tests.rs"]
mod prose_review;
/// The browser-tier tests of the parts of a text document.
#[cfg(test)]
#[path = "prose_section_tests.rs"]
mod prose_section;
/// The browser-tier tests of the picker of a special character.
#[cfg(test)]
#[path = "prose_sign_tests.rs"]
mod prose_sign;
/// The browser-tier tests of the spaces and the column widths of a document.
#[cfg(test)]
#[path = "prose_space_tests.rs"]
mod prose_space;
/// The figures of a Prose document in the status band.
pub(crate) mod prose_status;
/// The browser-tier tests of the suggestions of a document.
#[cfg(test)]
#[path = "prose_suggest_tests.rs"]
mod prose_suggest;
/// The walk over every control of a text document.
#[cfg(test)]
#[path = "prose_walk_tests.rs"]
mod prose_walk;
/// The settings dialog the avatar menu opens.
mod settings_dialog;
/// The member list of the share dialog.
mod share;
/// The sync state in the header: a dot and a label.
mod sync_badge;
/// A mount for the wasm tests of the shell that cleans all it mounted.
#[cfg(test)]
mod test_mount;
/// The chords of a text on the two keyboards.
#[cfg(test)]
#[path = "text_chord_tests.rs"]
mod text_chord;
/// What a board lays out stays inside its canvas, its group or its window.
#[cfg(test)]
#[path = "toile_edges_tests.rs"]
mod toile_edges;
/// The browser-tier tests of each entry of a board, from its press.
#[cfg(test)]
#[path = "toile_entries_tests.rs"]
mod toile_entries;
/// The browser-tier tests of a file dropped on a board, and of its show.
#[cfg(test)]
#[path = "toile_files_tests.rs"]
mod toile_files;
/// The commands of a board that cannot run on the selection.
#[cfg(test)]
#[path = "toile_off_tests.rs"]
mod toile_off;
/// A board as its page mounts it, for the tests of its entries.
#[cfg(test)]
#[path = "toile_page_tests.rs"]
mod toile_page;
/// The snap of a Toile user, kept in the account.
pub(crate) mod toile_snap;
/// The browser-tier tests of the bar over a text of Toile under edit.
#[cfg(test)]
#[path = "toile_text_bar_tests.rs"]
mod toile_text_bar;
/// The walk over every control of a board.
#[cfg(test)]
#[path = "toile_walk_tests.rs"]
mod toile_walk;
/// The browser-tier tests of each entry of a sheet, from its press.
#[cfg(test)]
#[path = "trame_entries_tests.rs"]
mod trame_entries;
/// The pictures dropped on a sheet.
mod trame_file_drop;
/// The controls of a sheet that keep their element.
#[cfg(test)]
#[path = "trame_kept_tests.rs"]
mod trame_kept;
/// The commands of a sheet that cannot run on the selection.
#[cfg(test)]
#[path = "trame_off_tests.rs"]
mod trame_off;
/// A sheet as its page mounts it, for the tests of its entries.
#[cfg(test)]
#[path = "trame_page_tests.rs"]
mod trame_page;
/// The browser-tier tests of a sheet its user may only read.
#[cfg(test)]
#[path = "trame_reader_tests.rs"]
mod trame_reader;
/// The walk over every control of a sheet.
#[cfg(test)]
#[path = "trame_walk_tests.rs"]
mod trame_walk;
/// The notice of a page whose edits no longer reach the relay.
mod unsaved;
/// What the version history asks of the page.
mod version_desk;
/// The version history: its list, and the header of an open version.
mod version_history;
/// The walk over every control of a page.
#[cfg(test)]
#[path = "walk_tests.rs"]
mod walk;

use app_root::AppRoot;
pub(crate) use app_root::{AccountMenu, AccountWiring};
use commands::read_only_words;
pub(crate) use commands::{AppHandler, CommandPath, spends};
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) use departure::DepartureDialog;
pub(crate) use departure::Departures;
pub(crate) use header::{SHORTCUTS_CHORD, ShortcutsDialog};
pub(crate) use mount::{DocPeers, LimitsContext, Relays, ShellSlots, ShellWiring, mount_shell};
pub(crate) use share::InviteLink;
pub(crate) use unsaved::say_read_only;
