//! How the panes of Murmure sit in the regions of the shell, and the toasts
//! an event raises.

use crate::MurmurePane;
use ambre_chrome::{ShellRegion, Toasts};
use ambre_core::Flag as _;

/// Surface a root the seek could not reach as a toast (the Murmure threads
/// spec). A channel or a space that could not open is told the same way
/// (`MURMURE-549`, `MURMURE-550`). So is a channel change or a direct message
/// that failed (`MURMURE-580`, `MURMURE-581`). The launcher names no Murmure
/// variant. A no-op for every other event.
pub fn notify_event<S>(toasts: &Toasts, ev: &ambre_bus::UiEvent<S, crate::message::Murmure>) {
    if let Some(text) = crate::ui::notices::warning_of(ev) {
        toasts.warning(text);
    }
}

/// The region of the shell a pane is in. The channel list is the sidebar,
/// a channel the content, and a thread, the members or the pins the panel.
pub fn focus_of(pane: MurmurePane) -> ShellRegion {
    match pane {
        MurmurePane::ChannelList => ShellRegion::Sidebar,
        MurmurePane::Channel { .. } => ShellRegion::Content,
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } | MurmurePane::Pins { .. } => {
            ShellRegion::Panel
        }
    }
}

/// Whether the panel is open: only while the user is in a thread, in the
/// member list or in the pinned messages.
pub fn panel_open(pane: MurmurePane) -> ambre_chrome::Openness {
    ambre_chrome::Openness::from_bool(matches!(
        pane,
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } | MurmurePane::Pins { .. }
    ))
}

/// The accessible name of the panel: what it holds.
pub fn panel_label(pane: MurmurePane) -> &'static str {
    match pane {
        MurmurePane::Members { .. } => ambre_commands::tr!("Members"),
        MurmurePane::Pins { .. } => ambre_commands::tr!("Pinned messages"),
        _ => ambre_commands::tr!("Thread"),
    }
}
