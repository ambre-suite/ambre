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
/// The rows the two header menus take from the command tables.
mod header;
/// The mount of the shell and the wiring it takes.
mod mount;
/// The browser-tier tests of the Murmure shell at a set width.
#[cfg(test)]
#[path = "murmure_regions_tests.rs"]
mod murmure_regions;
/// The browser-tier tests of the shell stylesheet at a set width.
#[cfg(test)]
#[path = "narrow_tests.rs"]
mod narrow;
/// The view state of the context panel, kept on this device.
mod panel;
/// The figures of a Prose document in the status band.
pub(crate) mod prose_status;
/// The settings dialog the avatar menu opens.
mod settings_dialog;
/// The member list of the share dialog.
mod share;
/// The sync state in the header: a dot and a label.
mod sync_badge;

use app_root::AppRoot;
pub(crate) use commands::{AppHandler, CommandPath};
pub(crate) use mount::{DocPeers, Relays, ShellSlots, ShellWiring, mount_shell};
pub(crate) use share::InviteLink;
