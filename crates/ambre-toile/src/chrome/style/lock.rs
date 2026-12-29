//! What a lock takes from the context panel: a selection it holds whole takes
//! no write, so its controls are off (`TOILE-UI-591`). The lock itself stays,
//! which gives them back.

use ambre_chrome::Availability;
use leptos::prelude::*;

use crate::ui::menu::LockMix;
use crate::ui::style::StyleModel;

/// Whether a control that writes the selection can act.
pub(super) fn unless_held(model: RwSignal<Option<StyleModel>>) -> Signal<Availability> {
    let held =
        Memo::new(move |_| model.with(|m| m.as_ref().is_some_and(|m| m.locks == LockMix::Locked)));
    Signal::derive(move || {
        if held.get() {
            Availability::Disabled
        } else {
            Availability::Enabled
        }
    })
}

/// `section` with each of its controls as `free` says.
pub(super) fn held_section(free: Signal<Availability>, section: AnyView) -> AnyView {
    let off = move || free.get() == Availability::Disabled;
    view! { <fieldset class="toile-set" prop:disabled=off>{section}</fieldset> }.into_any()
}
