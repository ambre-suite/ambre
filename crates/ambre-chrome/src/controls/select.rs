//! A list of choices drawn by the chrome, which the keyboard opens, walks
//! and closes as a native select does.

use ambre_commands::{Key, Reach};
use ambre_core::Flag as _;
use ambre_core::index::Pos;
use ambre_core::{Css, Px};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos_icons::Icon;

use super::place::{Stretch, aligned, hang, seen};
use crate::menu::{MenuKey, MenuRow, Openness, Selected, initial, menu_key};
use crate::{ChoiceRow, ChoiceView, ControlSize};

/// The space between a button and its open list.
const GAP: Px<Css> = Px::<Css>::new(4.0);

/// The place of the choice an open list moves to on `ev`, from `at`, or what
/// else the key does. Tab leaves a list, as a native select lets it.
fn list_key(ev: &web_sys::KeyboardEvent, at: Pos<MenuRow>, initials: &[char]) -> MenuKey {
    let Some(key) = Key::from_dom(&crate::typed_key(ev)) else {
        return MenuKey::Pass;
    };
    if key == Key::Tab {
        return MenuKey::Dismiss;
    }
    menu_key(key, crate::command::modifiers_of(ev), at, initials)
}

/// The options of a rendered list, in order.
fn options(list: &web_sys::Element) -> Vec<web_sys::HtmlElement> {
    let Ok(found) = list.query_selector_all("[role=\"option\"]") else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|i| found.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        .collect()
}

/// Hang `list`, which is shown over the page, from `button`. A height an earlier opening set
/// is taken off first, so the list measures its own.
fn hang_list(button: &web_sys::Element, list: &web_sys::HtmlElement) {
    let css = |value: f64| Px::<Css>::new(value as f32);
    let style = list.style();
    let _ = style.remove_property("max-height");
    let trigger = button.get_bounding_client_rect();
    let trigger_box = Stretch {
        top: css(trigger.top()),
        bottom: css(trigger.bottom()),
    };
    let tall = css(f64::from(list.offset_height()));
    let place = hang(trigger_box, tall, GAP, seen());
    let left = aligned(css(trigger.left()), css(f64::from(list.offset_width())));
    for (name, value) in [
        ("left", left),
        ("top", place.top),
        ("max-height", place.bottom - place.top),
    ] {
        let _ = style.set_property(name, &format!("{}px", value.get()));
    }
}

/// A list of choices behind a button that shows the current one. It opens
/// under the button, or above it at the bottom of the window, and a press
/// outside closes it.
///
/// The keyboard opens it with Enter, Space or the down arrow. The arrows,
/// Home, End and a first letter move, Enter picks, and Escape or Tab close.
/// `selected` is `None` for a mixed selection, or for a value no choice
/// names, which shows `placeholder`. The button shows the face of the
/// current choice, as each row shows its own.
#[component]
pub fn Select(
    /// The accessible name. It may change while the control stays.
    #[prop(into)]
    label: Signal<String>,
    choices: Vec<ChoiceView>,
    #[prop(into)] selected: Signal<Option<Pos<ChoiceRow>>>,
    on_pick: Callback<Pos<ChoiceRow>>,
    #[prop(into, default = Signal::stored(ambre_commands::tr!("Mixed").to_owned()))]
    placeholder: Signal<String>,
    #[prop(optional)] reach: Option<Reach>,
    #[prop(optional)] size: ControlSize,
    /// A trigger that names the list instead of its current choice, as a
    /// menu button of a floating bar does, with its glyph. The list still
    /// marks the current choice (`CHROME-246`).
    #[prop(default = None)]
    caption: Option<(icondata::Icon, String)>,
    /// The words the closed trigger shows in place of the current choice,
    /// while it holds some. A default entry shows its name alone, and an
    /// automatic entry the size it draws. The list still
    /// marks the current choice.
    #[prop(optional)]
    shown_as: Option<Signal<Option<String>>>,
) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let root = NodeRef::<leptos::html::Span>::new();
    let trigger = NodeRef::<leptos::html::Button>::new();
    let list = NodeRef::<leptos::html::Div>::new();
    let initials: Vec<char> = choices.iter().map(|c| initial(&c.label)).collect();
    let count = choices.len();

    let close = move || {
        if let Some(list) = list.get_untracked() {
            let _ = list.hide_popover();
        }
        open.set(Openness::Closed);
    };
    let press = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if open.get_untracked() == Openness::Closed {
            return;
        }
        let inside = root
            .get_untracked()
            .zip(ev.target())
            .and_then(|(r, t)| t.dyn_into::<web_sys::Node>().ok().map(|n| (r, n)))
            .is_some_and(|(r, n)| r.contains(Some(&n)));
        if !inside {
            close();
        }
    });
    on_cleanup(move || press.remove());

    // Open under the trigger. The keyboard takes the focus to the current
    // choice; a pointer leaves it on the canvas.
    let open_list = move |focus: Openness| {
        let (Some(button), Some(list)) = (trigger.get_untracked(), list.get_untracked()) else {
            return;
        };
        // The attribute follows the signal on a later tick. An element still
        // hidden has no height and refuses the focus, so show it now.
        list.set_hidden(false);
        // Over the page, no box that scrolls or cuts holds the list.
        let _ = list.show_popover();
        hang_list(&button, &list);
        open.set(Openness::Open);
        if focus == Openness::Open {
            let index = selected
                .get_untracked()
                .and_then(Pos::to_index)
                .unwrap_or(0);
            if let Some(option) = options(&list).get(index) {
                let _ = option.focus();
            }
        }
    };
    let pick = move |p: Pos<ChoiceRow>| {
        on_pick.run(p);
        close();
        if let Some(button) = trigger.get_untracked() {
            let _ = button.focus();
        }
    };
    let on_trigger_key = move |ev: web_sys::KeyboardEvent| {
        if matches!(crate::typed_key(&ev).as_str(), "Enter" | " " | "ArrowDown") {
            ev.prevent_default();
            open_list(Openness::Open);
        }
    };
    let keys = initials.clone();
    let on_list_key = move |ev: web_sys::KeyboardEvent| {
        let Some(list) = list.get_untracked() else {
            return;
        };
        let items = options(&list);
        let active = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element());
        let here = items
            .iter()
            .position(|o| active.as_ref() == Some(o.as_ref()))
            .map_or(Pos::ZERO, Pos::from_usize);
        match list_key(&ev, here, &keys) {
            MenuKey::Focus(p) => {
                ev.prevent_default();
                if let Some(o) = p.to_index().and_then(|i| items.get(i)) {
                    let _ = o.focus();
                }
            }
            MenuKey::Choose(p) => {
                ev.prevent_default();
                if let Some(i) = p.to_index().filter(|&i| i < count) {
                    pick(Pos::from_usize(i));
                }
            }
            MenuKey::Dismiss => {
                if crate::typed_key(&ev) != "Tab" {
                    ev.prevent_default();
                }
                close();
                if let Some(button) = trigger.get_untracked() {
                    let _ = button.focus();
                }
            }
            MenuKey::Pass => {}
        }
    };

    let current = {
        let choices = choices.clone();
        move || {
            selected
                .get()
                .and_then(Pos::to_index)
                .and_then(|i| choices.get(i).cloned())
        }
    };
    let current_face = current.clone();
    let caption_text = caption.as_ref().map(|(_, text)| text.clone());
    let shown = move || {
        caption_text
            .clone()
            .or_else(|| shown_as.and_then(|s| s.get()))
            .unwrap_or_else(|| current().map_or_else(|| placeholder.get(), |c| c.label))
    };
    let shown_face = move || current_face().and_then(|c| c.face);
    let caption_icon = caption.map(|(icon, _)| view! { <Icon icon=icon /> });
    let rows = choices
        .into_iter()
        .enumerate()
        .map(|(i, choice)| {
            let p = Pos::<ChoiceRow>::from_usize(i);
            let is = move || selected.get() == Some(p);
            view! {
                <div
                    class="ambre-select-option"
                    role="option"
                    tabindex="-1"
                    data-reach=choice.reach.map(|r| r.marker())
                    style:font-family=choice.face
                    style:font-size=choice.look.and_then(|l| l.css_size())
                    style:font-weight=choice.look.map(|l| if l.weight == ambre_core::Weight::Bold { "700" } else { "400" })
                    style:font-style=choice.look.map(|l| if l.slant == ambre_core::Slant::Italic { "italic" } else { "normal" })
                    style:color=choice.look.and_then(|l| l.ink).map(|ink| ink.to_string())
                    aria-selected=move || Selected::from_bool(is()).aria()
                    on:mousedown=move |ev| ev.prevent_default()
                    on:click=move |_| pick(p)
                >
                    {choice.icon.map(|icon| view! { <Icon icon=icon /> })}
                    <span>{choice.label}</span>
                    {choice.hint.map(|hint| view! {
                        <span class="ambre-select-hint" aria-hidden="true">{hint}</span>
                    })}
                </div>
            }
        })
        .collect_view();

    view! {
        <span class="ambre-select" node_ref=root data-reach=reach.map(|r| r.marker())>
            <button
                r#type="button"
                class="ambre-select-trigger"
                node_ref=trigger
                data-size=size.as_str()
                aria-haspopup="listbox"
                aria-expanded=move || open.get().aria()
                aria-label=move || label.get()
                on:mousedown=move |ev| ev.prevent_default()
                on:click=move |_| match open.get_untracked() {
                    Openness::Open => close(),
                    Openness::Closed => open_list(Openness::Closed),
                }
                on:keydown=on_trigger_key
            >
                {caption_icon}
                <span class="ambre-select-value" style:font-family=shown_face>
                    {shown}
                </span>
                <Icon icon=icondata::LuChevronDown />
            </button>
            <div
                class="ambre-select-list"
                popover="manual"
                role="listbox"
                aria-label=move || label.get()
                node_ref=list
                hidden=move || open.get() == Openness::Closed
                on:keydown=on_list_key
            >
                {rows}
            </div>
        </span>
    }
    .into_any()
}
