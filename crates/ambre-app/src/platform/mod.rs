// ambre-app/src/platform/mod.rs
// ============================================================================
// Leaf platform helpers for the launcher. Command dispatch, Sync-worker spawn
// and postMessage, theme injection, dev-login URL and localStorage plumbing,
// the canvas context-menu and keyboard installers, and small formatting
// utilities. All pure glue with no reactive state of their own.
// ============================================================================

use super::*;
use ambre_chrome::commands::PasteForm;
pub(crate) use clipboard::{
    async_clipboard, file_bytes, open_file_picker, paste_from_clipboard, read_clipboard_blob,
};
pub(crate) use file_open::{OpenedFile, open_ambre_file_picker, open_plaintext_container};

/// The browser glue of the launcher: storage, workers, theme and page listeners.
mod browser;
/// The file picker and the reads of the clipboard.
mod clipboard;
/// The open of a native `.ambre` file.
mod file_open;
/// The files a user gives a message composer.
pub(crate) mod message_files;
/// The build the server offers.
mod offered;
pub(crate) use message_files::{files_of, hand_files, install_murmure_file_drop};

pub(crate) use offered::{Offered, offered_build};

pub(super) use browser::{
    SyncInbox, boot_hint, boot_theme, browser_language, device_choice, fetch_dev_mode,
    forget_boot_hint, forget_volumes, forget_word, inject_theme, install_board_file_drop,
    install_canvas_context_menu, install_command_keys, keep_audio_only, keep_boot_hint,
    keep_device_choice, keep_gain, keep_setting_word, keep_volumes, keep_word, keyboard,
    name_thread_script, post_to_worker, post_to_worker_with_port, reader_locale, relay_pressure,
    reload, set_theme, spawn_call_worker, spawn_sync_worker, stored_audio_only, stored_gain,
    stored_volumes, stored_word, switch_theme, system_scheme,
};
#[cfg(test)]
pub(crate) use browser::{apply_theme_attr, listen_chords};
#[cfg(feature = "dev-login")]
pub(crate) use browser::{forget_dev_user, remember_dev_user, stored_dev_user};
