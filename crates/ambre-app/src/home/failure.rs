// ambre-app/src/home/failure.rs
// ============================================================================
// What the home shows of a listing that failed or dropped an entry
// (`ambre-spec-launcher.md` section 2, a listing that fails).
// ============================================================================

use ambre_bus::RestCommand;
use ambre_core::id::{Document, Id};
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

/// The bad notice of `research/mockups/launcher.html`, the one of a full
/// storage: a failed or a partial listing reads in it (`CHROME-587`,
/// `CHROME-588`). `act` follows the words.
fn bad_notice(class: &'static str, head: &'static str, line: String, act: AnyView) -> AnyView {
    view! {
        <div class=class role="alert">
            <Icon icon=icondata::LuCloudOff />
            <div><b>{head}</b>" "{line}{act}</div>
        </div>
    }
    .into_any()
}

/// A first listing that failed: the failure in its words, and Retry, which
/// asks the listing again (`CHROME-587`, `CHROME-590`).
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
    let mut line = ambre_chrome::commands::failure::api(&failure);
    line.push('.');
    bad_notice(
        "ambre-home-notice ambre-home-notice-bad ambre-home-list-failed",
        ambre_chrome::commands::tr!(
            "Your documents did not load:",
            "Vos documents ne se sont pas charg\u{e9}s\u{a0}:"
        ),
        line,
        view! {
            <div class="ambre-home-notice-act">
                <button class="ambre-home-btn ambre-home-retry" on:click=retry>
                    {ambre_chrome::commands::tr!("Retry", "R\u{e9}essayer")}
                </button>
            </div>
        }
        .into_any(),
    )
}

/// The words that name each entry the last listing dropped by its document,
/// `None` when it dropped none (`CHROME-588`).
pub(crate) fn unreadable_names(dropped: &[Option<Id<Document>>]) -> Option<String> {
    (!dropped.is_empty()).then(|| {
        let mut names = String::new();
        for entry in dropped {
            if !names.is_empty() {
                names.push_str(", ");
            }
            match entry {
                Some(document_id) => names.push_str(&document_id.to_string()),
                None => names.push_str(ambre_chrome::commands::tr!("(no id)", "(sans id)")),
            }
        }
        names.push('.');
        names
    })
}

/// The notice that names the entries the last listing dropped, in the words
/// of [`unreadable_names`].
pub(super) fn unreadable_notice(names: &Option<String>) -> Option<AnyView> {
    names.as_ref().map(|names| {
        bad_notice(
            "ambre-home-notice ambre-home-notice-bad ambre-home-unreadable",
            ambre_chrome::commands::tr!(
                "Unreadable, left out of the list:",
                "Illisibles, \u{e9}cart\u{e9}s de la liste\u{a0}:"
            ),
            names.clone(),
            ().into_any(),
        )
    })
}
