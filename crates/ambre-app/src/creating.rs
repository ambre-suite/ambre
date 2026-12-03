//! The create the launcher asked the Logic thread for, until it answers
//! (`BUS-047`, `BUS-048`). The Logic thread mints the id and writes the first
//! state. The launcher opens the document once the local store holds that
//! state, so a reload of a cross-kind create finds it. A failure, or no
//! answer within the wait, shows an error and opens nothing.

use std::cell::RefCell;
use std::rc::Rc;

use ambre_bus::DocType;
use ambre_chrome::Toasts;
use ambre_core::id::{Document, Id};
use ambre_core::{Ms, TimeSpan};
use ambre_logic::app::LogicCommand;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

use crate::outbox::ShellOutbox;

/// How long the launcher waits for the first state of a new document.
const CREATE_WAIT: TimeSpan<Ms> = TimeSpan::new(10_000);

/// What a New document row needs to ask for a create: the launcher's outbox
/// to the Logic thread, and the toasts that show a failure. The shell
/// provides it beside its wiring, so a row reads these two alone.
#[derive(Clone)]
pub(crate) struct Creator {
    pub(crate) to_logic: ShellOutbox,
    pub(crate) toasts: Toasts,
}

/// The open a create waits to run, and the token of its wait.
struct Waiting {
    open: Box<dyn FnOnce(DocType, Id<Document>)>,
    /// Compared by address, so a late timer never ends a newer create.
    token: Rc<()>,
}

thread_local! {
    /// The one create the page waits for. A new create replaces it.
    static WAITING: RefCell<Option<Waiting>> = const { RefCell::new(None) };
}

/// Ask the Logic thread for a document of `doc_type`, and run `open` once
/// the local store holds its first state.
pub(crate) fn ask(
    to_logic: &ShellOutbox,
    toasts: Toasts,
    doc_type: DocType,
    open: impl FnOnce(DocType, Id<Document>) + 'static,
) {
    let token = Rc::new(());
    WAITING.with(|w| {
        *w.borrow_mut() = Some(Waiting {
            open: Box::new(open),
            token: Rc::clone(&token),
        });
    });
    if !to_logic
        .send(LogicCommand::CreateDocument { doc_type })
        .accepted()
    {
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
        (waiting.open)(doc_type, document_id);
    }
}

/// The create failed: the page waits for it no more, and the switchboard
/// shows the error.
pub(crate) fn failed() {
    WAITING.with(|w| w.borrow_mut().take());
}

/// End the waiting create with an error, and open nothing.
fn give_up(toasts: Toasts) {
    WAITING.with(|w| w.borrow_mut().take());
    let notice = crate::switchboard::create_failure();
    toasts.raise(notice.kind, notice.voice, notice.text);
}
