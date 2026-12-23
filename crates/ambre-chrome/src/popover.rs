//! The behaviour every popover of a panel shares. It closes on a press
//! outside and moves the focus into its menu once open. A list among visual
//! values ends its button on an arrow (`CHROME-399`).

use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;
use wasm_bindgen::JsCast;

use crate::{Openness, focus_first_item};

/// The classes of the button of a list among visual values: its preview of
/// the current value, then an arrow (`CHROME-399`).
pub const PREVIEW_LIST_CLASS: ambre_core::StaticKey<ambre_core::CssClasses> =
    ambre_core::StaticKey::new("ambre-preview-list");

/// Close `open` on any pointer-down outside `root`: a press on the canvas
/// falls outside the control, so the popover dismisses.
pub fn close_outside<E>(open: RwSignal<Openness>, root: NodeRef<E>)
where
    E: leptos::html::ElementType,
    E::Output: JsCast + Clone + 'static,
{
    let handle = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == Openness::Closed {
            return;
        }
        let inside = root
            .get_untracked()
            .and_then(|r| r.dyn_into::<web_sys::Node>().ok())
            .zip(ev.target())
            .and_then(|(root, target)| target.dyn_into::<web_sys::Node>().ok().map(|n| (root, n)))
            .is_some_and(|(root, node)| root.contains(Some(&node)));
        if !inside {
            open.set(Openness::Closed);
        }
    });
    on_cleanup(move || handle.remove());
}

/// Move the focus into the menu `menu` once `open` opens it, so the
/// keyboard reaches its items (`CHROME-027`).
pub fn focus_on_open(open: RwSignal<Openness>, menu: NodeRef<html::Div>) {
    Effect::new(move |_| {
        if open.get() == Openness::Open
            && let Some(menu) = menu.get()
        {
            focus_first_item(&menu);
        }
    });
}

/// The arrow after the preview on the button of a list among visual values
/// (`CHROME-399`). It tells a list from a button that runs at once.
pub fn list_arrow() -> impl IntoView {
    view! {
        <span class="ambre-preview-arrow" aria-hidden="true">
            <Icon icon=icondata::LuChevronDown />
        </span>
    }
}
