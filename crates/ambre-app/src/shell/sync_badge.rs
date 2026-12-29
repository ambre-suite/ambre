// ambre-app/src/shell/sync_badge.rs
// ============================================================================
// The sync state in the header: a dot and a label, both read from one signal.
// The stylesheet hides the label below the tablet width (`CHROME-058`), so a
// phone shows the dot alone.
// ============================================================================

use super::super::{ChromeStatus, Hydration};
use crate::chrome_status::Saves;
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

/// Why the edits of the page are not saved, for the pointer that rests on the
/// sync state (`CHROME-757`).
fn unsaved_title(saves: Saves) -> Option<&'static str> {
    match saves {
        Saves::Kept => None,
        Saves::Retries => Some(ambre_chrome::commands::tr!(
            "The server does not take your last changes yet. They are kept on this device, and Ambre sends them again by itself."
        )),
        Saves::Stopped => Some(ambre_chrome::commands::tr!(
            "The server refused your last changes. They are kept on this device, and a reload of the page sends them."
        )),
        Saves::Barred => Some(ambre_chrome::commands::tr!(
            "The server refused your last changes, since you can only read this document now. They are kept on this device alone."
        )),
    }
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
                SyncShown::OnTrouble => {
                    now.hydrating != Hydration::Idle
                        || !now.connected.is_connected()
                        || now.held != crate::CapHold::Clear
                        || now.saves != Saves::Kept
                }
            }
        }>
            {move || {
                let now = status.get();
                if let Some(title) = unsaved_title(now.saves) {
                    return view! {
                        <span class="ambre-sync ambre-sync-held" title=title>
                            <span class="dot held"></span>
                            <span>{ambre_chrome::commands::tr!("Not saved")}</span>
                        </span>
                    }
                    .into_any();
                }
                match now.held {
                    // A change the cap refused reads Not saved, in the danger
                    // colour, on a phone too (`CHROME-482`).
                    crate::CapHold::Mine | crate::CapHold::Owner => {
                        let title = if now.held == crate::CapHold::Owner {
                            ambre_chrome::commands::tr!(
                                "The relay refused the last change: the owner of this document has no space left. The change stays on this device."
                            )
                        } else {
                            ambre_chrome::commands::tr!(
                                "The relay refused the last change: your account has no space left. The change stays on this device."
                            )
                        };
                        view! {
                            <span class="ambre-sync ambre-sync-held" title=title>
                                <span class="dot held"></span>
                                <span>{ambre_chrome::commands::tr!("Not saved")}</span>
                                <span class="label">{ambre_chrome::commands::tr!(": storage full")}</span>
                            </span>
                        }
                        .into_any()
                    }
                    crate::CapHold::Clear => view! {
                        <span class="ambre-sync">
                            <span class=now.dot_class()></span>
                            <span class="label">{now.label()}</span>
                        </span>
                    }
                    .into_any(),
                }
            }}
        </Show>
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "sync_badge_tests.rs"]
mod tests;
