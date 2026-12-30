//! The picker of a cross reference
//! (`features/ambre-spec-prose-cross-references.md section 4`).
//!
//! It lists the headings, the pictures and the notes, and asks what the
//! reference shows. It hands the view one press, and the view sends the one
//! command.

use ambre_chrome::commands::Key;
use ambre_chrome::{ChoiceRow, ChoiceView, SegmentBar};
use ambre_commands::{TitleWords, words};
use ambre_core::index::Pos;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::ProseSignals;
use crate::message::{CrossRefKind, RefGroup, RefTarget};
use crate::ui::references::RefPick;

/// The three lists, in the order of their tabs.
const GROUPS: [RefGroup; 3] = [RefGroup::Headings, RefGroup::Figures, RefGroup::Notes];

/// What the reference shows, as the picker asks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shows {
    Words,
    Page,
    Number,
    /// The words of the user, which outlive the target.
    Own,
}

impl Shows {
    /// The choices for a target of `group`, the default one first. A
    /// picture has no number, and a note no words of its own.
    const fn of(group: RefGroup) -> &'static [Self] {
        match group {
            RefGroup::Headings => &[Self::Words, Self::Page, Self::Number, Self::Own],
            RefGroup::Figures => &[Self::Words, Self::Page, Self::Own],
            RefGroup::Notes => &[Self::Number, Self::Page, Self::Own],
        }
    }

    /// What a new reference to a target of `group` shows until the user
    /// chooses.
    const fn first(group: RefGroup) -> Self {
        match group {
            RefGroup::Headings | RefGroup::Figures => Self::Words,
            RefGroup::Notes => Self::Number,
        }
    }

    const fn label(self, group: RefGroup) -> TitleWords {
        match (self, group) {
            (Self::Words, RefGroup::Figures) => words!("Its caption"),
            (Self::Words, _) => words!("Its text"),
            (Self::Page, _) => words!(ctxt = "reference", "Page"),
            (Self::Number, _) => words!(ctxt = "reference", "Number"),
            (Self::Own, _) => words!("Own words"),
        }
    }
}

const fn group_label(group: RefGroup) -> TitleWords {
    match group {
        RefGroup::Headings => words!("Headings"),
        RefGroup::Figures => words!("Figures"),
        RefGroup::Notes => words!("Notes"),
    }
}

/// The name of a target in the list. A picture may have no caption, and a
/// note no text yet.
fn row_label(target: &RefTarget) -> String {
    let words = match target.group {
        RefGroup::Figures if target.words.is_empty() => {
            ambre_commands::tr!("Picture with no caption")
        }
        _ => target.words.as_str(),
    };
    match target.number {
        Some(number) => format!("{number}. {words}"),
        None => words.to_owned(),
    }
}

/// Why the list is empty.
fn nothing_words(group: RefGroup, query: &str) -> String {
    match group {
        _ if !query.is_empty() => ambre_commands::trf!("Nothing holds \"{query}\".", query = query),
        RefGroup::Headings => ambre_commands::tr!("The document has no heading.").to_owned(),
        RefGroup::Figures => ambre_commands::tr!("The document has no picture.").to_owned(),
        RefGroup::Notes => ambre_commands::tr!("The document has no note.").to_owned(),
    }
}

fn word(label: TitleWords) -> ChoiceView {
    ChoiceView {
        label: ambre_commands::shown(&label).to_owned(),
        icon: None,
        reach: None,
        face: None,
        hint: None,
        look: None,
    }
}

/// The picker under the caret (`PROSE-UI-583`). The arrows move in the list
/// while a field keeps the focus, Enter inserts and Escape closes.
#[component]
pub fn ProseRefPicker(signals: ProseSignals) -> impl IntoView {
    let open = Memo::new(move |_| signals.ref_picker.with(Option::is_some));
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
        // The reference to the node outlives a closed picker.
        if outside && open.get_untracked() {
            signals.ref_pick.set(Some(RefPick::Close));
        }
    });
    on_cleanup(move || press.remove());
    let place = move |axis: fn(ambre_core::Point<ambre_core::Px<ambre_core::Css>>) -> String| {
        let at = signals.ref_picker.get()?;
        Some(axis(at.on_page(signals.canvas_origin.get())))
    };
    move || {
        open.get().then(|| {
            let body = picker_body(signals);
            view! {
                <div
                    class="ambre-ref-picker"
                    role="group"
                    aria-label=ambre_commands::tr!("Cross reference")
                    node_ref=root
                    style:left=move || place(|at| format!("min({}px, 100vw - 328px)", at.x.get()))
                    style:top=move || place(|at| format!("min({}px, 100dvh - 408px)", at.y.get() + 4.0))
                >
                    {body}
                </div>
            }
        })
    }
}

/// Hand the view the answer of the user, and the keys to the page.
fn answer(signals: ProseSignals, pick: RefPick) {
    signals.ref_pick.set(Some(pick));
    super::panel_focus::focus_text();
}

fn picker_body(signals: ProseSignals) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let own = RwSignal::new(String::new());
    let group = RwSignal::new(RefGroup::default());
    let shows = RwSignal::new(Shows::Words);
    let at = RwSignal::new(0_usize);
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let _ = field.focus();
        }
    });
    let rows = Memo::new(move |_| {
        let (group, query) = (group.get(), query.with(|q| q.trim().to_lowercase()));
        signals.ref_targets.with(|targets| {
            targets
                .iter()
                .flatten()
                .filter(|t| t.group == group && row_label(t).to_lowercase().contains(&query))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    // The press Insert makes. Own words that hold none make no press.
    let pick = Memo::new(move |_| {
        let target = rows.with(|rows| rows.get(at.get()).map(|row| row.target))?;
        let kind = match shows.get() {
            Shows::Words => CrossRefKind::Words,
            Shows::Page => CrossRefKind::PageNumber,
            Shows::Number => CrossRefKind::Number,
            Shows::Own => {
                let words = own.with(|own| own.trim().to_owned());
                if words.is_empty() {
                    return None;
                }
                CrossRefKind::CustomText(words)
            }
        };
        Some(RefPick::Insert(target, kind))
    });
    let insert = move || {
        if let Some(pick) = pick.get_untracked() {
            answer(signals, pick);
        }
    };
    let on_key = move |ev: web_sys::KeyboardEvent| {
        let typed = ev
            .target()
            .is_some_and(|t| t.dyn_into::<web_sys::HtmlInputElement>().is_ok());
        let count = rows.with_untracked(Vec::len);
        match Key::from_dom(&ambre_chrome::typed_key(&ev)) {
            Some(Key::ArrowDown) if count > 0 => at.update(|i| *i = (*i + 1) % count),
            Some(Key::ArrowUp) if count > 0 => at.update(|i| *i = (*i + count - 1) % count),
            Some(Key::Enter) if typed => insert(),
            Some(Key::Escape) => answer(signals, RefPick::Close),
            _ => return,
        }
        ev.prevent_default();
        ev.stop_propagation();
    };
    let list = move || {
        let rows = rows.get();
        if rows.is_empty() {
            // Nothing is said while the document has yet to answer.
            let words = signals
                .ref_targets
                .with(Option::is_some)
                .then(|| nothing_words(group.get(), query.get().trim()));
            return view! { <p class="ambre-code-none" role="status">{words}</p> }.into_any();
        }
        rows.into_iter()
            .enumerate()
            .map(|(i, target)| {
                let row = NodeRef::<leptos::html::Div>::new();
                Effect::new(move |_| {
                    if at.get() == i
                        && let Some(row) = row.get()
                    {
                        row.scroll_into_view_with_bool(false);
                    }
                });
                let page = target
                    .page
                    .map(|page| ambre_commands::trf!("page {page}", page = &page.to_string()));
                view! {
                    <div
                        id=format!("ambre-ref-{i}")
                        class="ambre-select-option"
                        class:on=move || at.get() == i
                        role="option"
                        node_ref=row
                        aria-selected=move || (at.get() == i).to_string()
                        on:mousedown=move |ev| ev.prevent_default()
                        on:click=move |_| at.set(i)
                        on:dblclick=move |_| insert()
                    >
                        <span class="ambre-ref-words">{row_label(&target)}</span>
                        <small>{page}</small>
                    </div>
                }
            })
            .collect_view()
            .into_any()
    };
    let tab = Callback::new(move |p: Pos<ChoiceRow>| {
        if let Some(picked) = GROUPS.get(p.to_usize()).copied() {
            group.set(picked);
            shows.set(Shows::first(picked));
            at.set(0);
        }
    });
    let shown = move || {
        let group = group.get();
        let choices = Shows::of(group);
        view! {
            <SegmentBar
                label=ambre_commands::tr!("The reference shows")
                choices=choices.iter().map(|s| word(s.label(group))).collect()
                selected=Signal::derive(move || {
                    choices.iter().position(|s| *s == shows.get()).map(Pos::from_usize)
                })
                on_pick=Callback::new(move |p: Pos<ChoiceRow>| {
                    if let Some(picked) = choices.get(p.to_usize()) {
                        shows.set(*picked);
                    }
                })
            />
        }
    };
    let own_field = move || {
        (shows.get() == Shows::Own).then(|| {
            let field = NodeRef::<leptos::html::Input>::new();
            Effect::new(move |_| {
                if let Some(field) = field.get() {
                    let _ = field.focus();
                }
            });
            view! {
                <input
                    node_ref=field
                    type="text"
                    maxlength="160"
                    aria-label=ambre_commands::tr!("Own words")
                    prop:value=own.get_untracked()
                    on:input=move |ev| own.set(event_target_value(&ev))
                />
            }
        })
    };
    view! {
        <div class="ambre-ref-body" on:keydown=on_key>
            <input
                node_ref=field
                type="search"
                role="combobox"
                aria-expanded="true"
                aria-controls="ambre-ref-rows"
                aria-activedescendant=move || format!("ambre-ref-{}", at.get())
                aria-label=ambre_commands::tr!("Search a target")
                placeholder=ambre_commands::tr!("Search a target")
                on:input=move |ev| {
                    query.set(event_target_value(&ev));
                    at.set(0);
                }
            />
            <SegmentBar
                label=ambre_commands::tr!("Target of the reference")
                choices=GROUPS.iter().map(|g| word(group_label(*g))).collect()
                selected=Signal::derive(move || {
                    GROUPS.iter().position(|g| *g == group.get()).map(Pos::from_usize)
                })
                on_pick=tab
            />
            <div id="ambre-ref-rows" class="ambre-code-rows" role="listbox"
                aria-label=ambre_commands::tr!("Target of the reference")>
                {list}
            </div>
            <span class="ambre-kit-label" aria-hidden="true">
                {ambre_commands::tr!("The reference shows")}
            </span>
            {shown}
            {own_field}
            <div class="ambre-confirm-actions">
                <button r#type="button" class="ambre-btn-secondary"
                    on:click=move |_| answer(signals, RefPick::Close)>
                    {ambre_commands::tr!("Cancel")}
                </button>
                <button r#type="button" class="ambre-btn-primary"
                    disabled=move || pick.with(Option::is_none)
                    on:click=move |_| insert()>
                    {ambre_commands::tr!("Insert")}
                </button>
            </div>
        </div>
    }
}
