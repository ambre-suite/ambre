//! The notice of a page whose edits no longer reach the relay. It stays until
//! the edits leave again or the user closes it (`CHROME-757`).

use ambre_chrome::commands::tr;
use ambre_chrome::{PageAccess, RaisedToast, ToastAction, ToastKind, Toasts, WhyReads};
use leptos::prelude::*;

use super::super::ChromeStatus;
use crate::chrome_status::{Saves, Shows};

/// Raise the notice as the edits of the open document stop, and take it off
/// the page once they leave again. A card in place of the document says enough.
/// `access` hears why the page of a writer reads only.
pub(super) fn follow(chrome_status: RwSignal<ChromeStatus>, toasts: Toasts, access: PageAccess) {
    let saves = Memo::new(move |_| {
        chrome_status.with(|status| match status.shows() {
            Shows::Document => status.saves,
            Shows::Card => Saves::Kept,
        })
    });
    Effect::new(move |last: Option<Saves>| {
        // The one that stands may be a second one, which a refused key raised
        // after the user closed the first: its words find it.
        if let Some(standing) = last.and_then(|last| raise(last, toasts)) {
            standing.dismiss();
        }
        let now = saves.get();
        access.set_why(if now == Saves::Stopped {
            WhyReads::Unsent
        } else {
            WhyReads::Role
        });
        let _ = raise(now, toasts);
        now
    });
}

/// Say why a write of the open document changed nothing. A page that no longer
/// saves says that, and the page of a reader that they can only read.
pub(crate) fn say_read_only(status: ChromeStatus, toasts: Toasts) {
    match status.saves {
        Saves::Stopped | Saves::Barred => {
            let _ = raise(status.saves, toasts);
        }
        Saves::Kept | Saves::Retries => {
            toasts.raise_once(ToastKind::Info, super::read_only_words());
        }
    }
}

/// The notice of `saves`, which stays. One stands at a time.
fn raise(saves: Saves, toasts: Toasts) -> Option<RaisedToast> {
    let (words, action) = match saves {
        Saves::Kept => return None,
        Saves::Retries => (
            tr!(
                "Your last changes are kept on this device. Ambre sends them as soon as the server takes them."
            ),
            None,
        ),
        Saves::Stopped => (
            tr!(
                "Your last changes are kept on this device and not sent. Reload the page to send them."
            ),
            Some(ToastAction {
                label: tr!("Reload").to_owned(),
                run: Callback::new(|()| crate::platform::reload()),
            }),
        ),
        Saves::Barred => (
            tr!(
                "You can only read this document now. Your last changes were not sent. Copy them if you need them."
            ),
            None,
        ),
    };
    Some(toasts.raise_to_stay(ToastKind::Warning, words, action))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "unsaved_tests.rs"]
mod tests;
