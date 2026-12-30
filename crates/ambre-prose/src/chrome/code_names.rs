//! The name at the top left of each code block, and the list of languages a
//! press on it opens
//! (`features/ambre-spec-prose-code-blocks.md section 4`).

use ambre_chrome::commands::{Key, Reach};
use ambre_core::{Css, Point, Px, Validated, View};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::ProseSignals;
use super::overlay::hex;
use crate::message::{BlockId, CodeLang, CodeName, Language};
use crate::ui::paint::PAPER;
use crate::ui::panel::{CODE_LANGUAGE, CodeAsk};

/// The list of languages, open for one block under the button that opened it.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeList {
    pub block: BlockId,
    pub name: CodeName,
    pub at: Point<Px<Css>>,
}

/// Open the list for `block` under the button pressed, or close it.
fn toggle(signals: ProseSignals, block: BlockId, name: CodeName, ev: &web_sys::MouseEvent) {
    let button = ev
        .current_target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
    let Some(button) = button else { return };
    let rect = button.get_bounding_client_rect();
    let at = Point::new(
        Px::<Css>::new(rect.left() as f32),
        Px::<Css>::new(rect.bottom() as f32),
    );
    signals.code_list.update(|open| {
        *open = match open {
            Some(_) => None,
            None => Some(CodeList { block, name, at }),
        };
    });
}

/// The section of the code block that holds the caret: its language
/// (`PROSE-UI-676`).
pub(super) fn code_section(signals: ProseSignals) -> AnyView {
    let focus = Memo::new(move |_| signals.code_names.with(|names| names.focus.clone()));
    let property = super::panel::prop(CODE_LANGUAGE);
    let label = property.title.pick(&ambre_chrome::language()).into_string();
    let named = label.clone();
    view! {
        <span class="ambre-kit-label" aria-hidden="true">{label}</span>
        <button
            r#type="button"
            class="ambre-select-trigger ambre-code-list-trigger"
            data-reach=Reach::Property(CODE_LANGUAGE).marker()
            aria-haspopup="listbox"
            aria-expanded=move || signals.code_list.with(Option::is_some).to_string()
            aria-label=move || {
                let name = focus.get().map(|f| f.name.to_string()).unwrap_or_default();
                format!("{named}: {name}")
            }
            on:mousedown=move |ev| ev.prevent_default()
            on:click=move |ev| {
                if let Some(focus) = focus.get_untracked() {
                    toggle(signals, focus.block, focus.name, &ev);
                }
            }
        >
            <span class="ambre-select-value">
                {move || focus.get().map(|f| f.name.to_string())}
            </span>
            {ambre_chrome::list_arrow()}
        </button>
    }
    .into_any()
}

/// The names over the code blocks in view (`PROSE-UI-678`). A press on one
/// opens the list. A reader reads the languages set, and presses none
/// (`PROSE-UI-652`).
#[component]
pub fn ProseCodeNames(signals: ProseSignals) -> impl IntoView {
    let px = |length: Px<View>| format!("{}px", length.get());
    let access = ambre_chrome::PageAccess::here();
    move || {
        let mut names = signals.code_names.get();
        let writes = access.writing() == ambre_chrome::Writing::Allowed;
        names.shown.retain(|s| writes || s.name != CodeName::Plain);
        if names.shown.is_empty() {
            return None;
        }
        let shown = names
            .shown
            .into_iter()
            .map(|shown| {
                let (block, name, text) = (shown.block, shown.name.clone(), shown.name.to_string());
                let (left, top, tall) = (px(shown.at.x), px(shown.at.y), px(shown.tall));
                let font = px(shown.tall * 0.52);
                if writes {
                    let label = ambre_commands::trf!("Language of the code: {text}", text = &text);
                    view! {
                        <button
                            r#type="button"
                            class="ambre-code-name"
                            style:left=left style:top=top style:height=tall style:font-size=font
                            aria-haspopup="listbox"
                            aria-label=label
                            on:mousedown=move |ev| ev.prevent_default()
                            on:click=move |ev| toggle(signals, block, name.clone(), &ev)
                        >
                            {text}
                            {ambre_chrome::list_arrow()}
                        </button>
                    }
                    .into_any()
                } else {
                    view! { <span class="ambre-code-name" style:left=left style:top=top style:height=tall style:font-size=font>{text}</span> }.into_any()
                }
            })
            .collect_view();
        let origin = signals.canvas_origin.get();
        Some(view! {
            <div
                class="ambre-prose-band ambre-code-names"
                style=("--prose-ink", hex(PAPER.ink))
                style:left=format!("{}px", origin.x.get())
                style:top=format!("{}px", origin.y.get())
                style:width=px(names.canvas.0)
                style:height=px(names.canvas.1)
            >
                {shown}
            </div>
        })
    }
}

/// The list of languages, with its search (`PROSE-UI-677`). The arrows move
/// in it while the field keeps the focus, Enter picks and Escape closes.
#[component]
pub fn ProseCodeList(signals: ProseSignals) -> impl IntoView {
    let root = NodeRef::<leptos::html::Div>::new();
    let press = window_event_listener(leptos::ev::pointerdown, move |ev| {
        let Some(root) = root.get_untracked() else {
            return;
        };
        let target = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        let inside = target.is_some_and(|t| {
            root.contains(Some(&t))
                || matches!(
                    t.closest(".ambre-code-name, .ambre-code-list-trigger"),
                    Ok(Some(_))
                )
        });
        if !inside {
            signals.code_list.set(None);
        }
    });
    on_cleanup(move || press.remove());
    // A caret in another block, or a scroll, leaves the list behind.
    Effect::new(move |before: Option<Option<_>>| {
        let now = signals
            .code_names
            .with(|n| n.shown.iter().map(|s| (s.block, s.at)).collect::<Vec<_>>());
        if before.flatten().is_some_and(|before| before != now) {
            signals.code_list.set(None);
        }
        Some(now)
    });
    move || {
        let open = signals.code_list.get()?;
        let query = RwSignal::new(String::new());
        let at = RwSignal::new(open.name.offered().iter().position(|n| *n == open.name));
        let field = NodeRef::<leptos::html::Input>::new();
        Effect::new(move |_| {
            if let Some(field) = field.get() {
                let _ = field.focus();
            }
        });
        let block = open.block;
        let held = open.name.clone();
        let left = format!("min({}px, 100vw - 236px)", open.at.x.get());
        let top = format!("min({}px, 100dvh - 336px)", open.at.y.get() + 4.0);
        let offered = StoredValue::new(open);
        // The languages the query keeps, by their name or by a spelling of
        // their tag.
        let names = Memo::new(move |_| {
            let query = query.get().trim().to_lowercase();
            let spelled = Validated::<CodeLang>::parse(query.clone())
                .ok()
                .and_then(|tag| Language::of(&tag));
            let mut names = offered.with_value(|open| open.name.offered());
            names.retain(|name| {
                name.to_string().to_lowercase().contains(&query)
                    || matches!(name, CodeName::Listed(l) if spelled == Some(*l))
            });
            names
        });
        let pick = move |name: &CodeName| {
            signals.code_list.set(None);
            signals.code_ask.set(Some(CodeAsk::Mark(block, name.tag())));
            super::panel_focus::focus_text();
        };
        let on_key = move |ev: web_sys::KeyboardEvent| {
            let count = names.with_untracked(Vec::len);
            let here = at.get_untracked();
            match Key::from_dom(&ambre_chrome::typed_key(&ev)) {
                Some(Key::ArrowDown) if count > 0 => {
                    at.set(Some(here.map_or(0, |i| (i + 1) % count)));
                }
                Some(Key::ArrowUp) if count > 0 => {
                    at.set(Some(here.map_or(count - 1, |i| (i + count - 1) % count)));
                }
                Some(Key::Enter) => {
                    let name = names.with_untracked(|n| n.get(here.unwrap_or(0)).cloned());
                    if let Some(name) = name {
                        pick(&name);
                    }
                }
                Some(Key::Escape) => {
                    signals.code_list.set(None);
                    signals.code_ask.set(Some(CodeAsk::Page));
                    super::panel_focus::focus_text();
                }
                _ => return,
            }
            ev.prevent_default();
            ev.stop_propagation();
        };
        let rows = move || {
            let names = names.get();
            if names.is_empty() {
                return view! {
                    <p class="ambre-code-none">{ambre_commands::tr!("No language has this name.")}</p>
                }
                .into_any();
            }
            names
                .into_iter()
                .enumerate()
                .map(|(i, name)| {
                    let (text, is_held) = (name.to_string(), name == held);
                    let row = NodeRef::<leptos::html::Div>::new();
                    Effect::new(move |_| {
                        if at.get() == Some(i)
                            && let Some(row) = row.get()
                        {
                            row.scroll_into_view_with_bool(false);
                        }
                    });
                    view! {
                        <div
                            id=format!("ambre-code-{i}")
                            class="ambre-select-option"
                            class:on=move || at.get() == Some(i)
                            role="option"
                            node_ref=row
                            aria-selected=is_held.to_string()
                            on:mousedown=move |ev| ev.prevent_default()
                            on:click=move |_| pick(&name)
                        >
                            {text}
                        </div>
                    }
                })
                .collect_view()
                .into_any()
        };
        Some(view! {
            <div class="ambre-code-list" node_ref=root style:left=left style:top=top on:keydown=on_key>
                <input
                    node_ref=field
                    type="search"
                    role="combobox"
                    aria-expanded="true"
                    aria-controls="ambre-code-rows"
                    aria-activedescendant=move || at.get().map(|i| format!("ambre-code-{i}"))
                    aria-label=ambre_commands::tr!("Search a language")
                    placeholder=ambre_commands::tr!("Search a language")
                    on:input=move |ev| {
                        query.set(event_target_value(&ev));
                        at.set(Some(0));
                    }
                />
                <div id="ambre-code-rows" class="ambre-code-rows" role="listbox"
                    aria-label=ambre_commands::tr!(ctxt = "code", "Language")>
                    {rows}
                </div>
            </div>
        })
    }
}
