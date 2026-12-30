// ambre-trame/src/chrome/comments.rs
// ============================================================================
// The comments section of the sheet's context panel
// (`features/ambre-spec-trame-cell-comments.md` section 4), wasm-only.
//
// It holds no state of its own beyond the texts being typed. It shows the
// threads the Logic thread last sent that sit on the active cell, and every
// press leaves as a `CommentIntent` (`ui::comments`). The engine stamps the
// author; the field never names one (`TRAME-FEAT-053`).
// ============================================================================

use ambre_chrome::For;
use ambre_chrome::commands::Reach;
use ambre_core::ThreadState;
use ambre_core::id::{Id, Thread};
use leptos::prelude::*;

use crate::message::{CellReply, CellThread, ReplyOwner};
use crate::ui::comment_edit_form_state as edit_form;
use crate::ui::comments::{CommentIntent, threads_at};
use crate::ui::panel::PanelSelection;

/// The `data-reach` word of the field that opens a thread. Comment of the
/// cell menu focuses the element that carries it (`TRAME-UI-225`).
fn new_comment_marker() -> String {
    Reach::Command(crate::ui::commands::COMMENT).marker()
}

/// Show the context panel and put the caret in the field that opens a
/// thread on the active cell (`TRAME-UI-225`). The panel may be collapsed,
/// so the focus waits for the next frame, when its body is in the page.
pub fn focus_new_comment() {
    ambre_chrome::show_panel();
    request_animation_frame(|| {
        let Some(document) = web_sys::window().and_then(|w| w.document()) else {
            return;
        };
        let selector = format!("[data-reach=\"{}\"] textarea", new_comment_marker());
        if let Ok(Some(field)) = document.query_selector(&selector)
            && let Ok(field) = leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(field)
        {
            let _ = field.focus();
            // The focus shows the field alone: its button follows it.
            if let Some(form) = field.parent_element() {
                form.scroll_into_view_with_bool(false);
            }
        }
    });
}

/// The body of the comments section: each thread of the active cell, then a
/// field that opens a new one (`TRAME-UI-222`).
pub fn comments_section(
    threads: RwSignal<Vec<CellThread>>,
    selection: RwSignal<PanelSelection>,
    on_comment: Callback<CommentIntent>,
) -> AnyView {
    let shown = Memo::new(move |_| {
        let at = selection.with(|s| s.active);
        threads.with(|all| threads_at(all, at))
    });
    let draft = RwSignal::new(String::new());
    let edit = RwSignal::new(edit_form::State::default());
    let post = move || {
        let text = draft.get_untracked();
        draft.set(String::new());
        on_comment.run(CommentIntent::Add { text });
    };
    view! {
        <div class="ambre-trame-comments">
            <For
                each=move || shown.get()
                key=|thread| thread.id.clone()
                children=move |thread| thread_card(thread.id, shown, edit, on_comment)
            />
            // The field and its button reach Comment, which focuses the
            // field (`TRAME-UI-225`).
            <ambre_chrome::WriterOnly>
            <div class="ambre-trame-comment-new" data-reach=new_comment_marker()>
                <textarea
                    class="ambre-kit-text ambre-trame-comment-field"
                    rows="2"
                    aria-label=ambre_commands::tr!("Comment on the cell")
                    placeholder=ambre_commands::tr!("Comment on the cell")
                    prop:value=move || draft.get()
                    on:input=move |ev| draft.set(event_target_value(&ev))
                    on:keydown=move |ev: web_sys::KeyboardEvent| {
                        // Enter posts; Shift+Enter breaks the line.
                        if ambre_chrome::typed_key(&ev) == "Enter" && !ev.shift_key() {
                            ev.prevent_default();
                            post();
                        }
                    }
                />
                <button
                    r#type="button"
                    class="ambre-kit-button ambre-trame-comment-post"
                    disabled=move || draft.with(|text| text.trim().is_empty())
                    on:click=move |_| post()
                >
                    {ambre_commands::tr!(ctxt = "comments", "Comment")}
                </button>
            </div>
            </ambre_chrome::WriterOnly>
        </div>
    }
    .into_any()
}

/// One thread: its replies under their names, a field that answers it, and
/// the buttons that resolve or reopen it and delete it.
///
/// The card lives as long as its thread shows. A reply of a peer then leaves
/// the words of an open field, and its caret, as they are (`CHROME-695`).
fn thread_card(
    id: Id<Thread>,
    shown: Memo<Vec<CellThread>>,
    edit: RwSignal<edit_form::State>,
    on_comment: Callback<CommentIntent>,
) -> impl IntoView {
    let id = StoredValue::new(id);
    let thread =
        Memo::new(move |_| shown.with(|all| all.iter().find(|t| t.id == id.get_value()).cloned()));
    let resolved = Memo::new(move |_| {
        thread.with(|t| t.as_ref().is_some_and(|t| t.state == ThreadState::Resolved))
    });
    let reply = RwSignal::new(String::new());
    let answer = Callback::new(move |()| {
        let text = reply.get_untracked();
        reply.set(String::new());
        on_comment.run(CommentIntent::Reply {
            thread: id.get_value(),
            text,
        });
    });
    let set_state = Callback::new(move |()| {
        on_comment.run(CommentIntent::SetState {
            thread: id.get_value(),
            state: if resolved.get_untracked() {
                ThreadState::Open
            } else {
                ThreadState::Resolved
            },
        });
    });
    let delete = Callback::new(move |()| {
        on_comment.run(CommentIntent::Delete {
            thread: id.get_value(),
        });
    });
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ambre_chrome::typed_key(&ev) == "Enter" {
            ev.prevent_default();
            answer.run(());
        }
    };
    let on_edit = Callback::new(move |msg| {
        if let Some(Some(intent)) = edit.try_update(|state| state.update(msg)) {
            on_comment.run(intent);
        }
    });
    view! {
        <div
            class="ambre-trame-comment-thread"
            data-resolved=move || resolved.get().then_some("true")
            data-reach=Reach::Property(crate::ui::panel::COMMENT_THREAD).marker()
        >
            <For
                each=move || thread.get().map(|t| t.replies).unwrap_or_default()
                key=|reply| reply.id
                children=move |reply| reply_row(id, reply, thread, edit, on_edit)
            />
            <ambre_chrome::WriterOnly>
                <input
                    type="text"
                    class="ambre-kit-text ambre-trame-comment-answer"
                    aria-label=ambre_commands::tr!("Reply")
                    placeholder=ambre_commands::tr!("Reply")
                    prop:value=move || reply.get()
                    on:input=move |ev| reply.set(event_target_value(&ev))
                    on:keydown=on_key
                />
                <div class="ambre-trame-comment-actions">
                    <button
                        r#type="button"
                        class="ambre-kit-button ambre-trame-comment-send"
                        disabled=move || reply.with(|text| text.trim().is_empty())
                        on:click=move |_| answer.run(())
                    >
                        {ambre_commands::tr!("Send")}
                    </button>
                    <button r#type="button" class="ambre-kit-button ambre-trame-comment-state" on:click=move |_| set_state.run(())>
                        {move || if resolved.get() {
                            ambre_commands::tr!("Reopen")
                        } else {
                            ambre_commands::tr!("Resolve")
                        }}
                    </button>
                    <button r#type="button" class="ambre-kit-button ambre-trame-comment-delete" on:click=move |_| delete.run(())>
                        {ambre_commands::tr!("Delete")}
                    </button>
                </div>
            </ambre_chrome::WriterOnly>
        </div>
    }
}

/// One reply: who wrote it, its day, and its text. Its author also gets an
/// Edit button, which turns the text into a field (`TRAME-UI-341`).
fn reply_row(
    thread: StoredValue<Id<Thread>>,
    reply: CellReply,
    held: Memo<Option<CellThread>>,
    edit: RwSignal<edit_form::State>,
    on_edit: Callback<edit_form::Msg>,
) -> impl IntoView {
    let id = reply.id;
    let mine = reply.owner == ReplyOwner::Me;
    let author = reply
        .author
        .as_ref()
        .map(|name| name.as_str().to_owned())
        .unwrap_or_default();
    let day = ambre_chrome::day_of(reply.created_at)
        .unwrap_or_else(|| ambre_commands::tr!("today").to_owned());
    // The reply as the thread holds it now, once its author corrected it.
    let now = Memo::new(move |_| {
        held.with(|t| t.as_ref()?.replies.iter().find(|r| r.id == id).cloned())
            .unwrap_or_else(|| reply.clone())
    });
    let editing = Memo::new(move |_| mine && edit.with(|e| e.edited() == Some(id)));
    let edited = move || {
        now.with(|r| r.edited_at.is_some()).then(|| {
            view! { <small class="ambre-trame-comment-edited">{ambre_commands::tr!("edited")}</small> }
        })
    };
    let button = NodeRef::<leptos::html::Button>::new();
    let begin = move |_| {
        on_edit.run(edit_form::Msg::EditPressed {
            thread: thread.get_value(),
            reply: id,
            text: now.with_untracked(|r| r.text.clone()),
        });
    };
    // The field that closes hands the keyboard back to the button.
    let end = Callback::new(move |msg| {
        on_edit.run(msg);
        if editing.get_untracked() {
            return;
        }
        // The button takes no focus until the page shows it again.
        request_animation_frame(move || {
            if let Some(button) = button.try_get_untracked().flatten() {
                let _ = button.focus();
            }
        });
    });
    view! {
        <div class="ambre-trame-comment-reply">
            <div class="ambre-trame-comment-head">
                <span class="ambre-trame-comment-author">{author}</span>
                <small class="ambre-trame-comment-day">{day}</small>
                {edited}
                {mine.then(|| view! {
                    <ambre_chrome::WriterOnly>
                        <button
                            r#type="button"
                            class="ambre-kit-button ambre-trame-comment-edit"
                            title=ambre_commands::tr!("Edit your comment")
                            node_ref=button
                            style:display=move || editing.get().then_some("none")
                            on:click=begin
                        >
                            {ambre_commands::tr!("Edit")}
                        </button>
                    </ambre_chrome::WriterOnly>
                })}
            </div>
            {move || if editing.get() {
                edit_field(edit, on_edit, end).into_any()
            } else {
                view! { <p class="ambre-trame-comment-text">{now.with(|r| r.text.clone())}</p> }
                    .into_any()
            }}
        </div>
    }
}

/// The text of a reply as a field, with Save and Cancel (`TRAME-UI-341`).
fn edit_field(
    edit: RwSignal<edit_form::State>,
    on_edit: Callback<edit_form::Msg>,
    end: Callback<edit_form::Msg>,
) -> impl IntoView {
    let field = NodeRef::<leptos::html::Textarea>::new();
    // The field takes the keyboard as it opens, the caret after the text.
    Effect::new(move |_| {
        if let Some(field) = field.get() {
            let last = field.value().encode_utf16().count() as u32;
            let _ = field.focus();
            let _ = field.set_selection_range(last, last);
        }
    });
    let blank = Memo::new(move |_| edit.with(|e| e.draft().trim().is_empty()));
    view! {
        <textarea
            class="ambre-kit-text ambre-trame-comment-correction"
            rows="3"
            aria-label=ambre_commands::tr!("Edit your comment")
            node_ref=field
            prop:value=move || edit.with(|e| e.draft().to_owned())
            on:input=move |ev| on_edit.run(edit_form::Msg::Typed(event_target_value(&ev)))
            on:keydown=move |ev: web_sys::KeyboardEvent| {
                // The keys of the field stay out of the grid.
                ev.stop_propagation();
                match ambre_chrome::typed_key(&ev).as_str() {
                    "Enter" if !ev.shift_key() => {
                        ev.prevent_default();
                        end.run(edit_form::Msg::SavePressed);
                    }
                    "Escape" => {
                        ev.prevent_default();
                        end.run(edit_form::Msg::Dismissed);
                    }
                    _ => {}
                }
            }
        ></textarea>
        <div class="ambre-trame-comment-actions">
            <button
                r#type="button"
                class="ambre-kit-button ambre-trame-comment-save"
                disabled=move || blank.get()
                on:click=move |_| end.run(edit_form::Msg::SavePressed)
            >
                {ambre_commands::tr!("Save")}
            </button>
            <button
                r#type="button"
                class="ambre-kit-button"
                on:click=move |_| end.run(edit_form::Msg::Dismissed)
            >
                {ambre_commands::tr!("Cancel")}
            </button>
        </div>
    }
}
