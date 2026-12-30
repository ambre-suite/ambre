//! The Slides section and the speaker notes of the context panel.

use crate::message::{Slide, SlideFormat, SlidePictureSize};
use crate::ui::deck::{self, DeckIntent, DeckSignals, FrameNotes, deck_label};
use crate::ui::presenter::{caret_through, notes_delta};
use ambre_chrome::Openness;
use ambre_core::Utf16;
use ambre_core::index::Pos;
use leptos::html;
use leptos::prelude::*;
use wasm_bindgen::JsCast as _;

/// The thumbnail of `frame`, blank until its picture lands (`TOILE-UI-495`).
fn thumb(deck: DeckSignals, frame: ambre_core::id::Id<ambre_core::id::Frame>) -> impl IntoView {
    let png = Memo::new(move |_| {
        deck.pictures
            .with(|held| held.get(&frame, SlidePictureSize::Thumb).cloned())
    });
    crate::chrome::slide_picture::slide_picture(png.into())
}

/// The Slides section: the frames the show plays, in its order, then the
/// frames it leaves out (`TOILE-UI-342`). A row holds its grip, its rank, its
/// thumbnail, its title and its removal. A drag of a row, or `Alt+Up` and
/// `Alt+Down` on it, moves that slide as one order (`TOILE-UI-490`).
pub(super) fn slides(deck: DeckSignals) -> AnyView {
    // The rank of the row a drag carries, until it lands on another row.
    let dragged = RwSignal::new(None::<Pos<Slide>>);
    let emit = move |intent: DeckIntent| deck.intent.set(Some(intent));
    let list = move || {
        let view = deck.view.get();
        deck::rows(&view)
            .iter()
            .cloned()
            .enumerate()
            .map(|(rank, frame)| (Pos::<Slide>::from_usize(rank), frame))
            .map(|(rank, frame)| {
                let label = deck_label(&frame, rank);
                let title = label.clone();
                view! {
                    <li
                        class="toile-slide-row"
                        tabindex="0"
                        draggable="true"
                        aria-label=title
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            let step = ambre_chrome::keybinding_from_event(&ev)
                                .and_then(deck::row_step);
                            if let Some(step) = step {
                                ev.prevent_default();
                                emit(DeckIntent::Shift(rank, step));
                            }
                        }
                        on:dragstart=move |_| dragged.set(Some(rank))
                        on:dragend=move |_| dragged.set(None)
                        on:dragover=|ev: web_sys::DragEvent| ev.prevent_default()
                        on:drop=move |ev: web_sys::DragEvent| {
                            ev.prevent_default();
                            if let Some(from) = dragged.get_untracked() {
                                dragged.set(None);
                                emit(DeckIntent::MoveTo(from, rank));
                            }
                        }
                    >
                        <span class="toile-slide-grip" aria-hidden="true">
                            <leptos_icons::Icon icon=icondata::LuGripVertical />
                        </span>
                        <button
                            r#type="button"
                            class="toile-slide-rank"
                            aria-label=ambre_commands::tr!("Go to slide")
                            on:click=move |_| emit(DeckIntent::Goto(rank))
                        >
                            {format!("{}", rank.number())}
                        </button>
                        <span class="toile-slide-thumb" aria-hidden="true">
                            {thumb(deck, frame.id.clone())}
                        </span>
                        <input
                            class="toile-slide-name"
                            aria-label=ambre_commands::tr!("Frame title")
                            placeholder=label
                            prop:value=frame.name.clone()
                            on:change=rename(deck, frame.id.clone())
                        />
                        <button
                            r#type="button"
                            class="toile-slide-remove"
                            aria-label=ambre_commands::tr!("Remove from the show")
                            on:click=move |_| emit(DeckIntent::Remove(rank))
                        >
                            <leptos_icons::Icon icon=icondata::LuX />
                        </button>
                    </li>
                }
            })
            .collect_view()
    };
    let pool = move || {
        let view = deck.view.get();
        let shown = deck::rows(&view).len();
        let off = deck::pool(&view).to_vec();
        if off.is_empty() {
            return (shown > 0)
                .then(|| {
                    view! {
                        <p class="toile-slides-all">
                            {ambre_commands::tr!("Every frame is in the show")}
                        </p>
                    }
                })
                .into_any();
        }
        off.into_iter()
            .enumerate()
            .map(|(rank, frame)| {
                let rank = Pos::<Slide>::from_usize(rank);
                let id = frame.id.clone();
                view! {
                    <div class="toile-slide-pool">
                        <input
                            class="toile-slide-name"
                            aria-label=ambre_commands::tr!("Frame title")
                            placeholder=deck_label(&frame, rank)
                            prop:value=frame.name.clone()
                            on:change=rename(deck, frame.id.clone())
                        />
                        <button
                            r#type="button"
                            class="toile-slide-add"
                            aria-label=ambre_commands::tr!("Add to the show")
                            on:click=move |_| emit(DeckIntent::Add(id.clone()))
                        >
                            <leptos_icons::Icon icon=icondata::LuPlus />
                        </button>
                    </div>
                }
            })
            .collect_view()
            .into_any()
    };
    let count = move || deck.view.with(|view| deck::rows(view).len());
    view! {
        <div class="toile-slides">
            <div class="toile-slides-head">
                <button
                    r#type="button"
                    class="toile-slides-by-position"
                    on:click=move |_| emit(DeckIntent::ByPosition)
                >
                    {ambre_commands::tr!("Order by position")}
                </button>
            </div>
            <ol class="toile-slides-list">{list}</ol>
            {pool}
            {new_slide(deck)}
            {move || (count() == 0).then(|| view! {
                <p class="ambre-kit-empty">
                    {ambre_commands::tr!("No frames to show yet")}
                </p>
            })}
        </div>
    }
    .into_any()
}

/// The shapes the arrow of the New slide button offers, each with its words.
const NEW_SLIDES: [(SlideFormat, ambre_commands::TitleWords); 4] = [
    (
        SlideFormat::Current,
        ambre_commands::words!("As the current slide"),
    ),
    (SlideFormat::Wide, ambre_commands::words!("Wide, 16:9")),
    (
        SlideFormat::Standard,
        ambre_commands::words!("Standard, 4:3"),
    ),
    (SlideFormat::A4, ambre_commands::words!("A4 page")),
];

/// The New slide button of the section, and the arrow that opens the shapes a
/// slide can take (`TOILE-UI-552`).
fn new_slide(deck: DeckSignals) -> impl IntoView {
    let open = RwSignal::new(Openness::Closed);
    let close = move || open.set(Openness::Closed);
    let list_ref = NodeRef::<html::Div>::new();
    let add = move |format| {
        deck.intent.set(Some(DeckIntent::NewSlide(format)));
        close();
    };
    Effect::new(move |_| {
        if open.get() == Openness::Open
            && let Some(list) = list_ref.get()
        {
            ambre_chrome::focus_first_item(&list);
        }
    });
    let tip = ambre_commands::find(
        crate::ui::commands::COMMANDS,
        crate::ui::menu_bar::NEW_SLIDE,
    )
    .and_then(|command| command.chord())
    .map(|chord| chord.to_string());
    view! {
        <div class="toile-new-slide">
            <button
                r#type="button"
                class="toile-new-slide-add"
                aria-keyshortcuts=tip.clone()
                title=tip
                on:click=move |_| add(SlideFormat::Current)
            >
                <leptos_icons::Icon icon=icondata::LuPlus />
                <span>{ambre_commands::tr!("New slide")}</span>
            </button>
            <button
                r#type="button"
                class="toile-new-slide-arrow"
                aria-label=ambre_commands::tr!("Shape of the new slide")
                aria-haspopup="menu"
                aria-expanded=move || (open.get() == Openness::Open).to_string()
                on:click=move |_| open.update(|o| *o = o.toggled())
            >
                <leptos_icons::Icon icon=icondata::LuChevronDown />
            </button>
        </div>
        <ambre_chrome::Show when=move || open.get() == Openness::Open fallback=|| ()>
            <div
                class="toile-new-slide-list"
                role="menu"
                aria-label=ambre_commands::tr!("Shape of the new slide")
                node_ref=list_ref
                on:keydown=move |ev| {
                    if let Some(list) = list_ref.get_untracked() {
                        ambre_chrome::on_menu_keydown(&ev, &list, close);
                    }
                }
            >
                {NEW_SLIDES
                    .iter()
                    .map(|(format, words)| {
                        let format = *format;
                        view! {
                            <button
                                r#type="button"
                                role="menuitem"
                                class="ambre-menu-item"
                                on:click=move |_| add(format)
                            >
                                {ambre_commands::shown(words).to_owned()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
        </ambre_chrome::Show>
    }
}

/// The `change` handler of a title field: it names `frame` with what was
/// typed (`TOILE-247`). `change` rather than `input`, so one edit is one
/// command and one undo item (`TOILE-248`).
fn rename(
    deck: DeckSignals,
    frame: ambre_core::id::Id<ambre_core::id::Frame>,
) -> impl Fn(web_sys::Event) + 'static {
    move |ev: web_sys::Event| {
        let Some(field) = ev
            .target()
            .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        else {
            return;
        };
        deck.intent
            .set(Some(DeckIntent::Rename(frame.clone(), field.value())));
    }
}

/// The speaker notes of the lone selected frame (`TOILE-UI-491`). Each input
/// leaves as one splice against the text the area held, as the presenter's
/// editor sends it (`TOILE-UI-088`). A peer's write lands under the caret
/// without moving it (`TOILE-UI-316`).
pub(super) fn notes(deck: DeckSignals) -> AnyView {
    let area = NodeRef::<html::Textarea>::new();
    // A write the user did not type reaches the node here. The user's own
    // input already holds the text, so the guard leaves the caret alone.
    Effect::new(move |_| {
        let next = deck.notes.with(|n| n.as_ref().map(|n| n.text.clone()));
        let (Some(next), Some(node)) = (next, area.get()) else {
            return;
        };
        let shown = node.value();
        if shown != next {
            let start = node.selection_start().ok().flatten();
            let end = node.selection_end().ok().flatten();
            node.set_value(&next);
            if let (Some(start), Some(end)) = (start, end) {
                let start = caret_through(&shown, Pos::<Utf16>::new(start), &next);
                let end = caret_through(&shown, Pos::<Utf16>::new(end), &next);
                let _ = node.set_selection_range(start.get(), end.get());
            }
        }
    });
    view! {
        <textarea
            class="toile-notes"
            aria-label=ambre_commands::tr!("Speaker notes")
            placeholder=ambre_commands::tr!("What to say on this slide")
            node_ref=area
            prop:disabled=move || deck.notes.with(Option::is_none)
            on:input=move |ev| {
                let new = event_target_value(&ev);
                let Some(FrameNotes { frame, text: base }) = deck.notes.get_untracked() else {
                    return;
                };
                if let Some(delta) = notes_delta(&base, &new) {
                    deck.notes.set(Some(FrameNotes { frame: frame.clone(), text: new }));
                    deck.intent.set(Some(DeckIntent::EditNotes { frame, base, delta }));
                }
            }
        ></textarea>
    }
    .into_any()
}
