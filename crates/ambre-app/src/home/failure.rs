// ambre-app/src/home/failure.rs
// ============================================================================
// What the home shows of a first listing that failed (`ambre-spec-launcher.md`
// section 2, a listing that fails).
// ============================================================================

use ambre_bus::RestCommand;
use ambre_logic::app::LogicCommand;
use leptos::prelude::*;
use leptos_icons::Icon;

use super::Listing;
use crate::outbox::ShellOutbox;

impl super::Listing {
    /// The listing once a request for it fails with `failure`. A list that
    /// arrived once stays (`CHROME-587`).
    pub(crate) const fn failed(self, failure: ambre_core::ApiFailure) -> Self {
        match self {
            Self::Arrived => Self::Arrived,
            Self::Waiting | Self::Failed(_) => Self::Failed(failure),
        }
    }
}

/// A first listing that failed: the failure in its words, and Retry, which
/// asks the listing again (`CHROME-587`, `CHROME-590`). The look is the bad
/// notice of `research/mockups/launcher.html`, the one of a full storage.
pub(super) fn list_failed(
    failure: ambre_core::ApiFailure,
    listed: RwSignal<Listing>,
    to_logic: StoredValue<ShellOutbox, LocalStorage>,
) -> AnyView {
    let retry = move |_| {
        let sent = to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::ListDocuments,
            })
        });
        // A refused send leaves the failure and Retry in place (`BUS-018`).
        if sent.accepted() {
            listed.set(Listing::Waiting);
        }
    };
    view! {
        <div class="ambre-home-notice ambre-home-notice-bad ambre-home-list-failed" role="alert">
            <Icon icon=icondata::LuCloudOff />
            <div>
                <b>{ambre_chrome::commands::tr!(
                    "Your documents did not load:",
                    "Vos documents ne se sont pas charg\u{e9}s\u{a0}:"
                )}</b>
                " "
                {ambre_chrome::commands::failure::api(&failure)}
                "."
                <div class="ambre-home-notice-act">
                    <button class="ambre-home-btn ambre-home-retry" on:click=retry>
                        {ambre_chrome::commands::tr!("Retry", "R\u{e9}essayer")}
                    </button>
                </div>
            </div>
        </div>
    }
    .into_any()
}
