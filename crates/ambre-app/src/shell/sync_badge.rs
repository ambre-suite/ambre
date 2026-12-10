// ambre-app/src/shell/sync_badge.rs
// ============================================================================
// The sync state in the header: a dot and a label, both read from one signal.
// The stylesheet hides the label below the tablet width (`CHROME-058`), so a
// phone shows the dot alone.
// ============================================================================

use super::super::{ChromeStatus, Hydration};
use ambre_chrome::Show;
use leptos::prelude::*;

/// When the header shows the sync state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SyncShown {
    /// At every state: a document page, where a person checks that the work is saved.
    Always,
    /// While the link is down or the page syncs again alone: Murmure, where a message
    /// that sent already says so (`CHROME-397`).
    OnTrouble,
}

/// The header's sync state: a coloured dot and its label, at the states `shown` keeps.
#[component]
pub(super) fn SyncBadge(status: Signal<ChromeStatus>, shown: SyncShown) -> impl IntoView {
    view! {
        // A quiet header still shows the states of trouble: no link, or a sync again.
        <Show when=move || {
            let now = status.get();
            match shown {
                SyncShown::Always => true,
                SyncShown::OnTrouble => now.hydrating == Hydration::Hydrating || !now.connected.is_connected(),
            }
        }>
            <span class="ambre-sync">
                <span class=move || status.get().dot_class()></span>
                <span class="label">{move || status.get().label()}</span>
            </span>
        </Show>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sync_badge_tests.rs"]
mod tests;
