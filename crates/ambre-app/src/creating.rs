//! The create the launcher asked the Logic thread for, until it answers
//! (`BUS-047`, `BUS-048`). The Logic thread mints the id and writes the first
//! state. The launcher opens the document once the local store holds that
//! state, so a reload of a cross-kind create finds it. A failure, or no
//! answer within the wait, shows an error and opens nothing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ambre_bus::DocType;
use ambre_chrome::Toasts;
use ambre_core::id::{Document, Id};
use ambre_core::{Ms, TimeSpan};
use ambre_logic::app::LogicCommand;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use leptos::prelude::{RwSignal, Set};

use crate::input_gate::{Held, Typed};
use crate::outbox::ShellOutbox;

/// How long the launcher waits for the first state of a new document.
const CREATE_WAIT: TimeSpan<Ms> = TimeSpan::new(10_000);

/// What a New document row needs to ask for a create. It holds the outbox to
/// the Logic thread, the toasts of a failure and the kind shown busy. The
/// shell provides it beside its wiring.
#[derive(Clone)]
pub(crate) struct Creator {
    pub(crate) to_logic: ShellOutbox,
    pub(crate) toasts: Toasts,
    /// The kind whose create the page waits for. A failure clears it, so
    /// the control shows idle again (`CHROME-592`).
    pub(crate) pending: RwSignal<Option<DocType>>,
}

/// The open a create waits to run, and the token of its wait.
struct Waiting {
    open: Box<dyn FnOnce(DocType, Id<Document>)>,
    /// Cleared when the create ends with no open (`CHROME-592`).
    pending: RwSignal<Option<DocType>>,
    /// Whether the store holds the document already, as it holds a file that
    /// landed. A wait that ends then opens it as it stands (`DOCFILE-024`).
    stored: Option<(DocType, Id<Document>)>,
    /// Compared by address, so a late timer never ends a newer create.
    token: Rc<()>,
}

thread_local! {
    /// The one create the page waits for. A new create replaces it.
    static WAITING: RefCell<Option<Waiting>> = const { RefCell::new(None) };

    /// The document this page created last, until its open reads it.
    static FRESH: Cell<Option<Id<Document>>> = const { Cell::new(None) };

    /// Where the letters typed for that document stand.
    static LETTERS: Cell<Letters> = const { Cell::new(Letters::Here) };
}

/// sessionStorage key of the document the last page of this tab created and
/// left for. It never holds a letter: the storage would keep it in clear text.
const FRESH_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.create.fresh");

/// sessionStorage key of the same document, once a letter was typed for it on
/// the page that left.
const LOST_KEY: ambre_core::StaticKey<ambre_core::StorageKeys> =
    ambre_core::StaticKey::new("ambre.create.lost");

/// Where the letters typed for a document just created stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Letters {
    /// This page opens the document, and holds them.
    Here,
    /// This page leaves for the one that opens it, and takes none across.
    Leaving,
    /// The page that left took some with it.
    Lost,
}

/// Ask the Logic thread for a document of `doc_type`, and run `open` once
/// the local store holds its first state.
pub(crate) fn ask(
    creator: &Creator,
    doc_type: DocType,
    open: impl FnOnce(DocType, Id<Document>) + 'static,
) {
    wait(
        creator,
        doc_type,
        LogicCommand::CreateDocument { doc_type },
        None,
        open,
    );
}

/// Hand the Logic thread a file that landed as `document_id`. The store holds
/// its payload. `open` runs once the review the file brings is claimed
/// (`DOCFILE-024`). With no answer in time, `open` runs on the stored
/// payload, so a file always opens.
pub(crate) fn land(
    creator: &Creator,
    doc_type: DocType,
    document_id: Id<Document>,
    payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
    open: impl FnOnce(DocType, Id<Document>) + 'static,
) {
    let command = LogicCommand::LandFile {
        document_id,
        doc_type,
        payload,
    };
    wait(
        creator,
        doc_type,
        command,
        Some((doc_type, document_id)),
        open,
    );
}

/// Send `command`, and hold `open` until the Logic thread answers.
fn wait(
    creator: &Creator,
    doc_type: DocType,
    command: LogicCommand,
    stored: Option<(DocType, Id<Document>)>,
    open: impl FnOnce(DocType, Id<Document>) + 'static,
) {
    let token = Rc::new(());
    let toasts = creator.toasts;
    creator.pending.set(Some(doc_type));
    WAITING.with(|w| {
        *w.borrow_mut() = Some(Waiting {
            open: Box::new(open),
            pending: creator.pending,
            stored,
            token: Rc::clone(&token),
        });
    });
    if !creator.to_logic.send(command).accepted() {
        give_up(toasts);
        return;
    }
    let Some(window) = web_sys::window() else {
        return;
    };
    let expire = Closure::once_into_js(move || {
        let ours = WAITING.with(|w| {
            w.borrow()
                .as_ref()
                .is_some_and(|waiting| Rc::ptr_eq(&waiting.token, &token))
        });
        if ours {
            give_up(toasts);
        }
    });
    let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(
        expire.unchecked_ref(),
        CREATE_WAIT.to_timer_i32(),
    );
}

/// The local store holds the first state of `document_id`: the waiting
/// create opens it. A create no one waits for any more opens nothing.
pub(crate) fn created(doc_type: DocType, document_id: Id<Document>) {
    if let Some(waiting) = WAITING.with(|w| w.borrow_mut().take()) {
        // A file that landed has content its user has not seen here.
        FRESH.set(waiting.stored.is_none().then_some(document_id));
        (waiting.open)(doc_type, document_id);
    }
}

/// What the letters typed while `document_id` opens become (`CHROME-676`). A
/// board gives a letter no place, so it keeps none.
pub(crate) fn typed_into(doc_type: DocType, document_id: Id<Document>) -> Typed {
    if FRESH.get() == Some(document_id) && doc_type != DocType::Toile {
        Typed::Kept
    } else {
        Typed::Dropped
    }
}

/// The browser loads the page again to open `document_id`. When this page just
/// created it, the next one is told, so it holds the first letters
/// (`CHROME-750`).
pub(crate) fn leave_for(document_id: Id<Document>) {
    if FRESH.get() == Some(document_id) {
        LETTERS.set(Letters::Leaving);
        crate::signin::keep_document(&FRESH_KEY, document_id);
    }
}

/// A letter was typed for the new document. On a page that leaves, it is lost,
/// and the next page is told (`CHROME-751`).
pub(crate) fn typed(held: Held) {
    if held == Held::Some
        && LETTERS.get() == Letters::Leaving
        && let Some(document_id) = FRESH.get()
    {
        crate::signin::keep_document(&LOST_KEY, document_id);
    }
}

/// This page boots on `routed`. Reads what the page before it left, once: a
/// later load of the same address opens a document its user has seen.
pub(crate) fn arrive(routed: Option<Id<Document>>) {
    let take = crate::signin::take_document;
    let (fresh, lost) = (take(&FRESH_KEY), take(&LOST_KEY));
    if routed.is_some() && fresh == routed {
        FRESH.set(routed);
        LETTERS.set(if lost == routed {
            Letters::Lost
        } else {
            Letters::Here
        });
    }
}

/// Where the letters of the new document stand. A loss is read once, for one
/// notice. A page that leaves keeps its mark, since it may still lose one.
pub(crate) fn take_letters() -> Letters {
    let letters = LETTERS.get();
    if letters == Letters::Lost {
        LETTERS.set(Letters::Here);
    }
    letters
}

/// The create failed: the page waits for it no more, its control shows
/// idle again, and the switchboard shows the error (`CHROME-592`).
pub(crate) fn failed() {
    if let Some(waiting) = WAITING.with(|w| w.borrow_mut().take()) {
        waiting.pending.set(None);
    }
}

/// End the waiting create with an error, and open nothing. A file the store
/// holds already opens instead.
fn give_up(toasts: Toasts) {
    let stored = WAITING.with(|w| w.borrow().as_ref().and_then(|waiting| waiting.stored));
    if let Some((doc_type, document_id)) = stored {
        created(doc_type, document_id);
        return;
    }
    failed();
    let notice = crate::switchboard::create_failure();
    toasts.raise(notice.kind, notice.voice, notice.text);
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "creating_tests.rs"]
mod tests;
