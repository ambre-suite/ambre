//! The picker of a special character
//! (`features/ambre-spec-prose-special-characters.md section 4`).
//!
//! It draws the form state of `ui::sign_form_state`, and does what that
//! state asks.

use ambre_chrome::commands::Key;
use ambre_client_core::Sign;
use ambre_commands::{TitleWords, words};
use ambre_core::index::{Len, Pos};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::ProseSignals;
use crate::ui::sign_form_state::{
    Ask, Msg, SignColumn, SignPlace, SignStep, SignTab, State, is_blank,
};
use crate::ui::sign_picker::SignPick;
use crate::ui::signs::{SignGroup, name_of};

/// The columns of the grid on a desk, and of one no style sheet lays out.
const COLUMNS: Len<SignColumn> = Len::new(8);

const fn tab_label(tab: SignTab) -> TitleWords {
    match tab {
        SignTab::LastUsed => words!("Last used"),
        SignTab::Group(SignGroup::Punctuation) => words!("Punctuation"),
        SignTab::Group(SignGroup::Money) => words!("Money"),
        SignTab::Group(SignGroup::Maths) => words!("Maths"),
        SignTab::Group(SignGroup::Arrows) => words!("Arrows"),
        SignTab::Group(SignGroup::Letters) => words!("Letters"),
        SignTab::Group(SignGroup::Marks) => words!("Marks"),
    }
}

/// The picker under the caret (`PROSE-UI-708`). It keeps the column it opened
/// on, so a sign stays under the pointer while the text grows. It follows the
/// line of the caret.
#[component]
pub fn ProseSignPicker(signals: ProseSignals) -> impl IntoView {
    let open = Memo::new(move |_| signals.sign_picker.with(Option::is_some));
    let root = NodeRef::<leptos::html::Div>::new();
    // A press while the picker is closed is no answer: it may open it.
    let press = window_event_listener(leptos::ev::pointerdown, move |ev| {
        if !open.get_untracked() {
            return;
        }
        let target = ev.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
        let outside = root
            .get_untracked()
            .is_some_and(|root| !root.contains(target.as_ref()));
        if outside {
            leave(signals, SignPick::Close);
        }
    });
    on_cleanup(move || press.remove());
    let on_page = move |at: ambre_core::Point<ambre_core::Px<ambre_core::View>>| {
        at.on_page(signals.canvas_origin.get())
    };
    move || {
        open.get().then(|| {
            let body = picker_body(signals);
            let opened = signals.sign_picker.get_untracked();
            view! {
                <div
                    class="ambre-sign-picker"
                    role="group"
                    aria-label=ambre_commands::tr!("Special characters")
                    node_ref=root
                    style:left=move || {
                        opened.map(|at| format!("min({}px, 100vw - 348px)", on_page(at).x.get()))
                    }
                    style:top=move || {
                        let at = signals.sign_picker.get()?;
                        Some(format!("min({}px, 100dvh - 408px)", on_page(at).y.get() + 4.0))
                    }
                >
                    {body}
                </div>
            }
        })
    }
}

/// Hand the view what the user picked.
fn leave(signals: ProseSignals, pick: SignPick) {
    signals.sign_picks.update(|picks| picks.push(pick));
}

/// The columns the style sheet gives the grid.
fn columns_of(grid: &web_sys::Element) -> Len<SignColumn> {
    grid.owner_document()
        .and_then(|page| page.default_view())
        .and_then(|window| window.get_computed_style(grid).ok().flatten())
        .and_then(|style| style.get_property_value("grid-template-columns").ok())
        .filter(|tracks| tracks.contains("px"))
        .map_or(COLUMNS, |tracks| Len::of(tracks.split_whitespace().count()))
}

fn picker_body(signals: ProseSignals) -> impl IntoView {
    let state = RwSignal::new(State::new(signals.last_signs.get_untracked()));
    let field = NodeRef::<leptos::html::Input>::new();
    let grid = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        let (Some(field), Some(grid)) = (field.get(), grid.get()) else {
            return;
        };
        // The sheet of a phone has fewer columns. There a field that takes
        // the focus raises the keyboard over the signs.
        if columns_of(&grid) == COLUMNS {
            let _ = field.focus();
        } else if let Some(held) = grid.owner_document().and_then(|page| page.active_element()) {
            // The keyboard of the page leaves the sheet its room.
            let _ = held.unchecked_ref::<web_sys::HtmlElement>().blur();
        }
    });
    let tell = move |msg: Msg| match state.try_update(|state| state.update(msg)).flatten() {
        Some(Ask::Insert(sign)) => {
            leave(signals, SignPick::Insert(sign));
            signals.last_signs.update(|last| *last = last.using(sign));
        }
        Some(Ask::Undo) => signals.format.set(Some(crate::ui::commands::UNDO)),
        Some(Ask::Close) => leave(signals, SignPick::Close),
        None => {}
    };
    let on_key = move |ev: web_sys::KeyboardEvent| {
        let columns = || {
            grid.get_untracked()
                .map_or(COLUMNS, |grid| columns_of(&grid))
        };
        let on_button = ev
            .target()
            .is_some_and(|t| t.dyn_into::<web_sys::HtmlButtonElement>().is_ok());
        let primary = ev.ctrl_key() || ev.meta_key();
        let typed = ambre_chrome::typed_key(&ev);
        let msg = match Key::from_dom(&typed) {
            Some(Key::ArrowLeft) => Msg::Stepped(SignStep::Before),
            Some(Key::ArrowRight) => Msg::Stepped(SignStep::After),
            Some(Key::ArrowUp) => Msg::Stepped(SignStep::Above(columns())),
            Some(Key::ArrowDown) => Msg::Stepped(SignStep::Below(columns())),
            // Enter on a button presses that button.
            Some(Key::Enter) if !on_button => Msg::Confirmed,
            Some(Key::Escape) => Msg::Dismissed,
            _ if primary && !ev.shift_key() && typed.eq_ignore_ascii_case("z") => {
                if state.with_untracked(State::searches) {
                    return;
                }
                Msg::UndoPressed
            }
            _ => return,
        };
        ev.prevent_default();
        ev.stop_propagation();
        tell(msg);
    };
    let shown = Memo::new(move |_| state.with(State::shown));
    let searches = Memo::new(move |_| state.with(State::searches));
    let tabs = move || {
        (!searches.get()).then(|| {
            let groups = SignGroup::ALL.into_iter().map(SignTab::Group);
            let tabs = std::iter::once(SignTab::LastUsed).chain(groups).map(|tab| {
                view! {
                    <button
                        type="button"
                        class="ambre-sign-tab"
                        aria-pressed=move || (state.with(State::tab) == tab).to_string()
                        on:mousedown=keep_focus
                        on:click=move |_| tell(Msg::TabPicked(tab))
                    >
                        {ambre_commands::shown(&tab_label(tab))}
                    </button>
                }
            });
            view! {
                <div class="ambre-sign-tabs" role="group" aria-label=ambre_commands::tr!("Group of signs")>
                    {tabs.collect_view()}
                </div>
            }
        })
    };
    let cells = move || {
        let signs = shown.get();
        if signs.is_empty() {
            let words = if searches.get() {
                ambre_commands::tr!("No sign has this name. Its code works as well, such as 00B0.")
            } else {
                ambre_commands::tr!("The signs you insert come here.")
            };
            return view! { <p class="ambre-code-none" role="status">{words}</p> }.into_any();
        }
        signs
            .into_iter()
            .enumerate()
            .map(|(i, sign)| cell(state, Pos::from_usize(i), sign, Callback::new(tell)))
            .collect_view()
            .into_any()
    };
    view! {
        <div class="ambre-ref-body" on:keydown=on_key>
            <input
                node_ref=field
                type="search"
                role="combobox"
                autocomplete="off"
                spellcheck="false"
                aria-expanded="true"
                aria-controls="ambre-signs"
                aria-activedescendant=move || format!("ambre-sign-{}", state.with(State::at).get())
                aria-label=ambre_commands::tr!("Name or code of a sign")
                placeholder=ambre_commands::tr!("Name or code of a sign")
                on:input=move |ev| tell(Msg::Typed(event_target_value(&ev)))
            />
            {tabs}
            <div id="ambre-signs" class="ambre-signs" role="listbox" node_ref=grid
                aria-label=ambre_commands::tr!("Special characters")>
                {cells}
            </div>
            <div class="ambre-sign-foot">
                <span class="ambre-sign-name" role="status">
                    {move || state.with(State::name)}
                </span>
                <button
                    type="button"
                    class="ambre-btn-primary"
                    disabled=move || state.with(|state| state.current().is_none())
                    on:mousedown=keep_focus
                    on:click=move |_| tell(Msg::Confirmed)
                >
                    {ambre_commands::tr!("Insert")}
                </button>
            </div>
        </div>
    }
}

/// A press on a control leaves the focus in the field, so the letters typed
/// next search (`PROSE-UI-707`).
#[expect(clippy::needless_pass_by_value, reason = "a handler takes its event")]
fn keep_focus(ev: web_sys::MouseEvent) {
    ev.prevent_default();
}

/// One sign of the grid. A space shows its name, over half a row.
fn cell(
    state: RwSignal<State>,
    at: Pos<SignPlace>,
    sign: Sign,
    tell: Callback<Msg>,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    let on = Memo::new(move |_| state.with(State::at) == at);
    Effect::new(move |_| {
        if on.get()
            && let Some(node) = node.get()
        {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            node.scroll_into_view_with_scroll_into_view_options(&options);
        }
    });
    let name = name_of(sign);
    let words = if is_blank(sign) {
        name.clone()
    } else {
        sign.get().to_string()
    };
    view! {
        <div
            id=format!("ambre-sign-{}", at.get())
            class="ambre-sign"
            class:ambre-sign-blank=is_blank(sign)
            role="option"
            node_ref=node
            aria-label=name
            aria-selected=move || on.get().to_string()
            // The keys stay in the field.
            on:mousedown=keep_focus
            on:pointermove=move |ev| {
                if ev.pointer_type() == "mouse" && !on.get_untracked() {
                    tell.run(Msg::Pointed(at));
                }
            }
            on:click=move |_| tell.run(Msg::Pressed(at))
        >
            {words}
        </div>
    }
}
