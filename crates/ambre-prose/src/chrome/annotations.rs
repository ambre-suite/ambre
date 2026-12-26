//! The annotation chrome beside the page: the comment panel, the
//! suggestion popover
//! (`features/ambre-spec-prose-comments.md section 4`,
//! `features/ambre-spec-prose-track-changes.md section 4`).

use crate::message::SuggestionChange;
use crate::ui::annotate::AnnotationIntent;
use ambre_chrome::For;
use ambre_core::id::{Comment, Id};
use ambre_core::{Css, Px};
use leptos::prelude::*;

use super::signals::ProseSignals;

/// The width of the panel, in CSS pixels.
const PANEL_WIDTH: Px<Css> = Px::<Css>::new(260.0);
/// How far above the suggestion the popover sits, in CSS pixels.
const POPOVER_LIFT: Px<Css> = Px::<Css>::new(30.0);

/// The comment panel, right of the page: each open thread at the height of
/// its anchor. A click on a thread's text brings the anchor into view.
///
/// A card is keyed by its thread, so a move restyles it and never rebuilds
/// it. The field keeps its focus, and its text lives in `drafts`
/// (`PROSE-UI-231`).
#[component]
pub fn ProseCommentsPanel(signals: ProseSignals) -> impl IntoView {
    view! {
        <div
            class="ambre-prose-comments"
            style:position="fixed"
            style:top="0"
            style:right="8px"
            style:bottom="0"
            style:width=move || format!("{}px", PANEL_WIDTH.get())
            style:pointer-events="none"
            style:z-index="60"
            style:display=move || signals.threads.with(Vec::is_empty).then_some("none")
        >
            <For
                each=move || signals.threads.get()
                key=|entry| entry.thread.comment_id
                children=move |entry| thread_card(entry.thread.comment_id, signals)
            />
        </div>
    }
}

/// One thread: its replies, a field to answer, and a button to resolve it.
/// It reads its thread from the published list, so a move or a new reply
/// updates it in place.
fn thread_card(comment_id: Id<Comment>, signals: ProseSignals) -> impl IntoView {
    let send = move |intent| signals.intent.set(Some(intent));
    let entry = Memo::new(move |_| {
        signals.threads.with(|threads| {
            threads
                .iter()
                .find(|e| e.thread.comment_id == comment_id)
                .cloned()
        })
    });
    let take_draft = move || {
        signals
            .drafts
            .try_update(|drafts| drafts.remove(&comment_id))
            .flatten()
            .unwrap_or_default()
    };
    let post = move || {
        let text = take_draft();
        send(AnnotationIntent::Reply { comment_id, text });
    };
    view! {
        <div
            class="ambre-prose-thread"
            style:position="absolute"
            style:top=move || format!(
                "{}px",
                entry.with(|e| e.as_ref().map_or(0.0, |e| {
                    e.y.on_page(signals.canvas_origin.get().y).get()
                }))
            )
            style:left="0"
            style:right="0"
            style:pointer-events="auto"
        >
            <button
                class="ambre-prose-thread-focus"
                on:click=move |_| send(AnnotationIntent::Focus { comment_id })
            >
                {move || entry.with(|e| {
                    e.iter().flat_map(|e| &e.thread.replies).map(|r| view! {
                        <div class="ambre-prose-reply">
                            <span class="ambre-prose-reply-author">{r.author.as_ref().map(|name| name.as_str().to_owned()).unwrap_or_default()}</span>
                            <p class="ambre-prose-reply-text">{r.text.clone()}</p>
                        </div>
                    }).collect_view()
                })}
            </button>
            <ambre_chrome::WriterOnly>
            <div class="ambre-prose-thread-actions">
                <input
                    type="text"
                    class="ambre-prose-thread-input"
                    placeholder=ambre_commands::tr!("Reply")
                    prop:value=move || signals.drafts.with(|drafts| {
                        drafts.get(&comment_id).cloned().unwrap_or_default()
                    })
                    on:input=move |ev| {
                        let text = event_target_value(&ev);
                        signals.drafts.update(|drafts| {
                            if text.is_empty() {
                                drafts.remove(&comment_id);
                            } else {
                                drafts.insert(comment_id, text);
                            }
                        });
                    }
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        if ev.key() == "Enter" {
                            ev.prevent_default();
                            post();
                        }
                    }
                />
                <button class="ambre-prose-thread-send" on:click=move |_| post()>{ambre_commands::tr!("Send")}</button>
                <button
                    class="ambre-prose-thread-resolve"
                    on:click=move |_| {
                        // The user closes the thread: the draft goes with it.
                        take_draft();
                        send(AnnotationIntent::Resolve { comment_id });
                    }
                >
                    {ambre_commands::tr!("Resolve")}
                </button>
            </div>
            </ambre_chrome::WriterOnly>
        </div>
    }
}

/// The accept and reject buttons over the suggestion under the pointer, or
/// at the caret, and over no other (`PROSE-UI-148`, `PROSE-UI-272`).
#[component]
pub fn ProseSuggestionPopover(signals: ProseSignals) -> impl IntoView {
    move || {
        let origin = signals.canvas_origin.get();
        signals.hovered.get().map(|hovered| {
            let suggestion_id = hovered.suggestion_id;
            let (accept, reject) = match hovered.change {
                SuggestionChange::Insertion => (
                    ambre_commands::tr!("Accept the insertion"),
                    ambre_commands::tr!("Reject the insertion"),
                ),
                SuggestionChange::Replacement => (
                    ambre_commands::tr!("Accept the replacement"),
                    ambre_commands::tr!("Reject the replacement"),
                ),
                SuggestionChange::Deletion => (
                    ambre_commands::tr!("Accept the deletion"),
                    ambre_commands::tr!("Reject the deletion"),
                ),
            };
            let left = format!("{}px", hovered.rect.x0.on_page(origin.x).get());
            let top = format!(
                "{}px",
                (hovered.rect.y0.on_page(origin.y) - POPOVER_LIFT)
                    .max(Px::<Css>::ZERO)
                    .get()
            );
            view! {
                <div
                    class="ambre-prose-suggestion"
                    style:position="fixed"
                    style:left=left
                    style:top=top
                    style:z-index="61"
                    role="group"
                >
                    <button
                        class="ambre-prose-suggestion-accept"
                        aria-label=accept
                        on:click=move |_| signals
                            .intent
                            .set(Some(AnnotationIntent::Accept { suggestion_id }))
                    >
                        {ambre_commands::tr!("Accept")}
                    </button>
                    <button
                        class="ambre-prose-suggestion-reject"
                        aria-label=reject
                        on:click=move |_| signals
                            .intent
                            .set(Some(AnnotationIntent::Reject { suggestion_id }))
                    >
                        {ambre_commands::tr!("Reject")}
                    </button>
                </div>
            }
        })
    }
}
