// ambre-toile/src/chrome/comments.rs
// ============================================================================
// The comments panel and the drop composer (toile-comments). Two Leptos
// components over the shared signals `ui::comments::CommentSignals` carries:
//
//   * `CommentsPanel` -- the board-wide thread list, filterable by open /
//     resolved, and the one thread it shows whole. Every word it renders was
//     read back from the board (`TOILE-UI-023`); it answers nothing itself, and
//     re-reads on the view's cue (`TOILE-UI-310`).
//   * `CommentComposer` -- the field the comment tool opens where the user
//     clicked (`TOILE-UI-307`). The thread is born with its first message, so
//     nothing is written until the user posts.
//
// Every action leaves as a `CommentIntent` the canvas view drains: the DOM
// names no camera and holds no command queue.
// ============================================================================

use crate::message::{CommentMessage, CommentSummary, CommentThread, WrittenBy};
use leptos::html;
use leptos::prelude::*;

use crate::ui::PanelState;
use crate::ui::comment_edit_form_state as edit_form;
use crate::ui::comments::{CommentDraft, CommentIntent, ThreadFilter};
use ambre_core::id::{Id, Thread};
use ambre_core::{Authored, Instant};

/// The comments panel. `state` says whether it shows; the View menu, a pin click and
/// a fresh thread all set it. `list` and `open` are what the view read back
/// from the board; `on_intent` carries every action out.
#[component]
pub fn CommentsPanel(
    state: RwSignal<PanelState>,
    list: RwSignal<Vec<CommentSummary>>,
    open: RwSignal<Option<CommentThread>>,
    on_intent: Callback<CommentIntent>,
) -> impl IntoView {
    let filter = RwSignal::new(ThreadFilter::default());
    let reply = RwSignal::new(String::new());

    let edit = RwSignal::new(edit_form::State::default());
    let on_edit = Callback::new(move |msg: edit_form::Msg| {
        let asks = edit
            .try_update(|state| state.update(msg))
            .unwrap_or_default();
        for edit_form::Ask::Edit {
            thread,
            message,
            delta,
        } in asks
        {
            on_intent.run(CommentIntent::Edit {
                thread,
                message,
                delta,
            });
        }
    });
    // A read of the same thread keeps the field the user types in.
    let shown = Memo::new(move |_| open.with(|t| t.as_ref().map(|t| (t.id.clone(), t.resolved))));
    Effect::new(move |_| {
        on_edit.run(edit_form::Msg::ThreadShown(shown.get().map(|(id, _)| id)));
    });

    let close = move || {
        state.set(PanelState::Closed);
        open.set(None);
    };

    let send_reply = move || {
        let Some(thread) = open.with_untracked(|t| t.as_ref().map(|t| t.id.clone())) else {
            return;
        };
        let body = reply.get_untracked();
        if body.is_empty() {
            return;
        }
        reply.set(String::new());
        on_intent.run(CommentIntent::Reply { thread, body });
    };

    // Each thread the user opens says the panel is open. A memo keeps the
    // controls through that, so a press under way is not lost (`TOILE-UI-579`).
    let is_open = Memo::new(move |_| state.get().is_open());

    move || {
        is_open.get().then(|| {
            view! {
                <div class="ambre-comments-panel"
                    style:position="fixed" style:top="8px" style:right="8px" style:z-index="60">
                    <div class="ambre-comments-title">
                        <span class="ambre-comments-heading">{ambre_commands::tr!("Comments")}</span>
                        <button r#type="button" class="ambre-comments-close" aria-label=ambre_commands::tr!("Close") on:click=move |_| close()>
                            "x"
                        </button>
                    </div>

                    <div class="ambre-comments-filter">
                        {[
                            (ThreadFilter::All, ambre_commands::tr!("All")),
                            (ThreadFilter::Open, ambre_commands::tr!(ctxt = "threads", "Open")),
                            (ThreadFilter::Resolved, ambre_commands::tr!("Resolved")),
                        ]
                            .into_iter()
                            .map(|(f, label)| view! {
                                <button
                                    r#type="button"
                                    class="ambre-comments-filter-btn"
                                    aria-pressed=move || ambre_chrome::Pressed::from_bool(filter.get() == f).aria()
                                    on:click=move |_| filter.set(f)
                                >
                                    {label}
                                </button>
                            })
                            .collect_view()}
                    </div>

                    <ul class="ambre-comments-list">
                        {move || {
                            let f = filter.get();
                            list.get()
                                .into_iter()
                                .filter(|t| f.keeps(t.resolved))
                                .map(|t| {
                                    let anchor = t.anchor.clone();
                                    let id = t.id.clone();
                                    view! {
                                        <li class="ambre-comments-row">
                                            <button
                                                r#type="button"
                                                class="ambre-comments-row-btn"
                                                on:click=move |_| on_intent.run(CommentIntent::Focus {
                                                    thread: id.clone(),
                                                    anchor: anchor.clone(),
                                                })
                                            >
                                                <span class="ambre-comments-preview">{t.preview.clone()}</span>
                                                <span class="ambre-comments-count">{t.messages.get().to_string()}</span>
                                                {(t.resolved == crate::ui::comments::ThreadState::Resolved).then(|| view! {
                                                    <span class="ambre-comments-resolved">"resolved"</span>
                                                })}
                                            </button>
                                        </li>
                                    }
                                })
                                .collect_view()
                        }}
                    </ul>

                    {move || shown.get().map(|(id, resolved)| {
                        let thread = id.clone();
                        view! {
                            <div class="ambre-comments-thread">
                                <div class="ambre-comments-messages">
                                    <For
                                        each=move || {
                                            open.with(|t| t.as_ref().map(|t| t.messages.clone()))
                                                .unwrap_or_default()
                                                .into_iter()
                                                .enumerate()
                                                .collect::<Vec<_>>()
                                        }
                                        key=|(i, m)| (*i, m.author, m.ts, m.edited)
                                        let((_, m))
                                    >
                                        <Message thread=thread.clone() message=m open=open edit=edit on_edit=on_edit />
                                    </For>
                                </div>
                                <ambre_chrome::WriterOnly>
                                <div class="ambre-comments-reply">
                                    <input
                                        type="text"
                                        class="ambre-comments-input"
                                        aria-label=ambre_commands::tr!("Reply")
                                        placeholder=ambre_commands::tr!("Reply")
                                        prop:value=move || reply.get()
                                        on:input=move |ev| reply.set(event_target_value(&ev))
                                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                                            if ambre_chrome::typed_key(&ev) == "Enter" {
                                                ev.prevent_default();
                                                send_reply();
                                            }
                                        }
                                    />
                                    <button r#type="button" class="ambre-comments-send" on:click=move |_| send_reply()>
                                        {ambre_commands::tr!("Send")}
                                    </button>
                                    <button
                                        r#type="button"
                                        class="ambre-comments-resolve"
                                        on:click={
                                            let id = id.clone();
                                            move |_| on_intent.run(CommentIntent::Resolve {
                                                thread: id.clone(),
                                                state: match resolved {
                                                    crate::ui::comments::ThreadState::Open => crate::ui::comments::ThreadState::Resolved,
                                                    crate::ui::comments::ThreadState::Resolved => crate::ui::comments::ThreadState::Open,
                                                },
                                            })
                                        }
                                    >
                                        {if resolved == crate::ui::comments::ThreadState::Resolved { ambre_commands::tr!("Reopen") } else { ambre_commands::tr!("Resolve") }}
                                    </button>
                                </div>
                                </ambre_chrome::WriterOnly>
                            </div>
                        }
                    })}
                </div>
            }
        })
    }
}

/// One message of the open thread: who wrote it, when, and its body. Its author
/// also gets an Edit button, which turns the body into a field
/// (`TOILE-UI-565`).
#[component]
fn Message(
    thread: Id<Thread>,
    message: CommentMessage,
    /// The open thread, whose messages the save reads.
    open: RwSignal<Option<CommentThread>>,
    edit: RwSignal<edit_form::State>,
    on_edit: Callback<edit_form::Msg>,
) -> impl IntoView {
    let CommentMessage {
        author,
        by,
        ts,
        edited,
        body,
    } = message;
    let mine = by == WrittenBy::Me;
    let row = thread.clone();
    let editing = Memo::new(move |_| mine && edit.with(|e| e.edits(&row, ts)));
    let field = NodeRef::<html::Textarea>::new();
    // The field takes the focus as it opens, with the caret after the text.
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let end = field.value().encode_utf16().count() as u32;
            let _ = field.focus();
            let _ = field.set_selection_range(end, end);
        }
    });
    let save = move || {
        on_edit.run(edit_form::Msg::SavePressed(
            open.with_untracked(|t| t.as_ref().map(|t| t.messages.clone()))
                .unwrap_or_default(),
        ));
    };
    let shown = body.clone();
    let begin = move |_| {
        on_edit.run(edit_form::Msg::EditPressed {
            thread: thread.clone(),
            ts,
            body: body.clone(),
        });
    };
    let begin = StoredValue::new(begin);
    view! {
        <div class="ambre-comments-message">
            <span class="ambre-comments-author">{ambre_core::display_handle(&author).into_string()}</span>
            <span class="ambre-comments-time">{clock_label(ts)}</span>
            {edited.map(|_| view! {
                <span class="ambre-comments-edited">{ambre_commands::tr!("edited")}</span>
            })}
            {mine.then(|| view! {
                <ambre_chrome::WriterOnly>
                    <button
                        r#type="button"
                        class="ambre-comments-edit"
                        title=ambre_commands::tr!("Edit your comment")
                        style:display=move || editing.get().then_some("none")
                        on:click=move |ev| begin.with_value(|begin| begin(ev))
                    >
                        {ambre_commands::tr!("Edit")}
                    </button>
                </ambre_chrome::WriterOnly>
            })}
            {move || if editing.get() {
                view! {
                    <textarea
                        class="ambre-comments-field"
                        rows="3"
                        aria-label=ambre_commands::tr!("Edit your comment")
                        node_ref=field
                        prop:value=move || edit.with(|e| e.draft().to_owned())
                        on:input=move |ev| on_edit.run(edit_form::Msg::Typed(event_target_value(&ev)))
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            // The keys of the field stay out of the board.
                            ev.stop_propagation();
                            match ambre_chrome::typed_key(&ev).as_str() {
                                "Enter" if !ev.shift_key() => {
                                    ev.prevent_default();
                                    save();
                                }
                                "Escape" => {
                                    ev.prevent_default();
                                    on_edit.run(edit_form::Msg::Dismissed);
                                }
                                _ => {}
                            }
                        }
                    ></textarea>
                    <div class="ambre-comments-actions">
                        <button r#type="button" on:click=move |_| on_edit.run(edit_form::Msg::Dismissed)>
                            {ambre_commands::tr!("Cancel")}
                        </button>
                        <button r#type="button" class="ambre-comments-save" on:click=move |_| save()>
                            {ambre_commands::tr!("Save")}
                        </button>
                    </div>
                }
                .into_any()
            } else {
                view! { <p class="ambre-comments-body">{shown.clone()}</p> }.into_any()
            }}
        </div>
    }
}

/// The drop composer (`TOILE-UI-307`): a field at the click, whose first post
/// opens the thread. Escape abandons it, and nothing is written.
#[component]
pub fn CommentComposer(
    draft: RwSignal<Option<CommentDraft>>,
    on_intent: Callback<CommentIntent>,
) -> impl IntoView {
    let body = RwSignal::new(String::new());
    let field = NodeRef::<html::Input>::new();

    // Focus the field as the composer opens: the user types where they clicked.
    Effect::new(move |_| {
        if draft.get().is_some()
            && let Some(input) = field.get()
        {
            let _ = input.focus();
        }
    });

    let post = move || {
        let text = body.get_untracked();
        body.set(String::new());
        on_intent.run(CommentIntent::Post(text));
    };
    let discard = move || {
        body.set(String::new());
        on_intent.run(CommentIntent::Discard);
    };

    move || {
        draft.get().map(|d| {
            let (left, top) = (format!("{}px", d.at.x), format!("{}px", d.at.y));
            view! {
                <div
                    class="ambre-comment-composer"
                    style:position="fixed"
                    style:left=left
                    style:top=top
                    style:z-index="61"
                >
                    <input
                        type="text"
                        class="ambre-comment-composer-input"
                        aria-label=ambre_commands::tr!("Comment")
                        placeholder=ambre_commands::tr!("Comment")
                        node_ref=field
                        prop:value=move || body.get()
                        on:input=move |ev| body.set(event_target_value(&ev))
                        on:keydown=move |ev: web_sys::KeyboardEvent| {
                            match ambre_chrome::typed_key(&ev).as_str() {
                                "Enter" => { ev.prevent_default(); post(); }
                                "Escape" => { ev.prevent_default(); discard(); }
                                _ => {}
                            }
                        }
                    />
                    <button r#type="button" class="ambre-comment-composer-post" on:click=move |_| post()>
                        {ambre_commands::tr!("Post")}
                    </button>
                </div>
            }
        })
    }
}

/// The wall clock a message carries, rendered for the reader. Nothing orders by
/// it (`TOILE-FEAT-012`): it is shown and used for nothing else.
fn clock_label(ts: Instant<Authored>) -> String {
    let date = js_sys::Date::new(&(ts.get() as f64).into());
    date.to_locale_time_string("en-US")
        .as_string()
        .unwrap_or_default()
}
