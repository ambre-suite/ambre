// ambre-chrome/src/dialog.rs
// ============================================================================
// Native <dialog> modal (ambre-spec-chrome.md, CHROME-011 / CHROME-012).
//
// `showModal()` gives focus trap, inertness of the rest of the page, Escape to
// close and a `::backdrop` for free. None of it needs reimplementing. The
// component only bridges that native element to a Leptos `open` signal.
//
// A fullscreen modal freezes the canvas: battery saving, plus a free backdrop
// blur. The launcher provides a `ModalHold` once, and every `Dialog` takes it
// on open and gives it back on close or unmount. No caller wires the pause, so
// no caller can forget the resume.
// ============================================================================

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// What an open modal does to the frame loop, provided once by the launcher
/// as a context. `true` takes a hold, `false` releases it.
#[derive(Clone)]
pub struct ModalHold(Arc<dyn Fn(bool) + Send + Sync>);

impl ModalHold {
    /// A hold that calls `set(true)` when a modal opens and `set(false)` when
    /// it closes.
    pub fn new(set: impl Fn(bool) + Send + Sync + 'static) -> Self {
        Self(Arc::new(set))
    }

    /// The hold one dialog owns: taken at most once, released at most once.
    fn owned(self) -> OwnedHold {
        OwnedHold {
            hold: self,
            held: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// One dialog's share of the `ModalHold`. The flag pairs every take with one
/// release, so a close event repeated, or a close after an unmount, releases
/// nothing twice.
#[derive(Clone)]
struct OwnedHold {
    hold: ModalHold,
    held: Arc<AtomicBool>,
}

impl OwnedHold {
    fn take(&self) {
        if !self.held.swap(true, Ordering::Relaxed) {
            (self.hold.0)(true);
        }
    }

    fn release(&self) {
        if self.held.swap(false, Ordering::Relaxed) {
            (self.hold.0)(false);
        }
    }
}

/// What closes a modal besides its caller's signal.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dismissal {
    /// Escape and a click on the backdrop close it.
    #[default]
    Free,
    /// Only the caller closes it: Escape and the backdrop do nothing. For a
    /// modal whose content a stray key would lose for good, such as the
    /// recovery words shown once (`CHROME-137`).
    Explicit,
}

/// A modal dialog driven by an `open` signal.
///
/// Opening calls `show_modal()`; closing (Escape, backdrop click, or `open`
/// set to `Closed`) calls `close()`. The component keeps `open` in sync with the
/// native state in every direction, so callers can both command and observe it.
#[component]
pub fn Dialog(
    /// Visibility. Set `Closed` to close; the component sets it back on Escape
    /// and backdrop click so it always reflects the true state.
    open: RwSignal<crate::Openness>,
    /// Fired after the modal opens, for work of the caller's own. The frame
    /// loop is the `ModalHold`'s, not this callback's.
    #[prop(optional, into)]
    on_open: Option<Callback<()>>,
    /// Fired after the modal closes.
    #[prop(optional, into)]
    on_close: Option<Callback<()>>,
    /// Extra class on the `<dialog>` element, for per-dialog styling.
    #[prop(optional, into)]
    class: Option<ambre_core::StaticKey<ambre_core::CssClasses>>,
    /// The modal's accessible name, for one with no heading to name it.
    #[prop(optional, into)]
    label: Option<String>,
    /// What closes the modal besides `open`. Escape and the backdrop by
    /// default.
    #[prop(optional)]
    dismissal: Dismissal,
    children: ChildrenFn,
) -> impl IntoView {
    let dialog_ref = NodeRef::<html::Dialog>::new();
    let hold = use_context::<ModalHold>().map(ModalHold::owned);
    // A dialog unmounted while open fires no `close` event: give the hold
    // back here, or the loop stays suspended.
    if let Some(hold) = hold.clone() {
        on_cleanup(move || hold.release());
    }

    // What a close does, whoever closes. A callback outlived by the modal has
    // no one to notify.
    let close_hold = hold.clone();
    let closed = move || {
        if let Some(hold) = &close_hold {
            hold.release();
        }
        if let Some(cb) = on_close {
            let _ = cb.try_run(());
        }
    };
    // Whether the queued `close` event of a close by `open` is still to land.
    // That close did its work at once, so its event does nothing. The caller
    // may have asked for the modal again meanwhile (`CHROME-106`).
    let echo = Arc::new(AtomicBool::new(false));

    // Reflect `open` into the native modal state.
    let open_hold = hold;
    let (own_close, own_echo) = (closed.clone(), Arc::clone(&echo));
    Effect::new(move |_| {
        let want_open = open.get() == crate::Openness::Open;
        let Some(el) = dialog_ref.get() else { return };
        if want_open && !el.open() {
            let _ = el.show_modal();
            if let Some(hold) = &open_hold {
                hold.take();
            }
            if let Some(cb) = on_open {
                cb.run(());
            }
        } else if !want_open && el.open() {
            own_echo.store(true, Ordering::Relaxed);
            el.close(); // queues the native `close` event -> handle_close
            untrack(&own_close);
        }
    });

    // A close the browser made (Escape): sync the signal and notify. The event
    // is queued: a modal opened again before it lands is open now, and the
    // stale close must clear, release and notify nothing.
    let handle_close = move |_| {
        if echo.swap(false, Ordering::Relaxed) {
            return;
        }
        // A modal removed while open closes after its owner is gone, and the
        // cleanup above already gave the hold back.
        let Some(el) = dialog_ref.try_get_untracked() else {
            return;
        };
        if el.as_ref().is_some_and(|el| el.open()) {
            return;
        }
        // A browser may close a modal on Escape without a cancel event to
        // prevent. A modal only its caller closes then shows again.
        if dismissal == Dismissal::Explicit
            && open.try_get_untracked() == Some(crate::Openness::Open)
            && let Some(el) = el
        {
            let _ = el.show_modal();
            return;
        }
        open.set(crate::Openness::Closed);
        closed();
    };

    // A click whose target is the <dialog> element itself is a backdrop click
    // (clicks on the body/children target those nodes instead). Body padding
    // carries the inset, so the dialog element is only directly hit on the
    // backdrop.
    let handle_click = move |ev: web_sys::MouseEvent| {
        let on_backdrop = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlDialogElement>().ok())
            .is_some();
        if on_backdrop && dismissal == Dismissal::Free {
            open.set(crate::Openness::Closed);
        }
    };
    // Escape fires `cancel` first: preventing it keeps the modal open.
    let handle_cancel = move |ev: web_sys::Event| {
        if dismissal == Dismissal::Explicit {
            ev.prevent_default();
        }
    };

    let class = class
        .map(|c| format!("ambre-dialog {}", c.as_str()))
        .unwrap_or_else(|| "ambre-dialog".to_string());

    view! {
        <dialog
            node_ref=dialog_ref
            class=class
            aria-label=label
            on:close=handle_close
            on:cancel=handle_cancel
            on:click=handle_click
        >
            <div class="ambre-dialog-body">{children()}</div>
        </dialog>
    }
}

/// A question asked before an act that cannot be taken back.
///
/// `asked` opens and closes it. Its first child to take the focus must be the
/// one that cancels, so a stray Enter never confirms. Escape and the backdrop
/// run `on_cancel`. The focus then returns where it was, as for any modal.
#[component]
pub fn ConfirmDialog(
    /// Whether the question stands.
    #[prop(into)]
    asked: Signal<bool>,
    /// The question.
    #[prop(into)]
    title: Signal<String>,
    /// Fired when the modal closes, a confirmed one too: a caller that took
    /// the question away has nothing left to cancel.
    on_cancel: Callback<()>,
    children: ChildrenFn,
) -> impl IntoView {
    let open = RwSignal::new(crate::Openness::Closed);
    Effect::new(move |_| {
        open.set(if asked.get() {
            crate::Openness::Open
        } else {
            crate::Openness::Closed
        });
    });
    view! {
        <Dialog
            open=open
            on_close=on_cancel
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog")}
        >
            <h3>{move || title.get()}</h3>
            {children()}
        </Dialog>
    }
}
