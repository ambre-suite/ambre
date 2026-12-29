// ambre-trame/src/chrome/comments.rs
// ============================================================================
// The comments section of the sheet's context panel
// (`features/ambre-spec-trame-cell-comments.md` section 4), wasm-only.
//
// It holds no state of its own beyond the text being typed. It shows the
// threads the Logic thread last sent that sit on the active cell, and every
// press leaves as a `CommentIntent` (`ui::comments`). The engine stamps the
// author; the field never names one (`TRAME-FEAT-053`).
// ============================================================================

use ambre_chrome::For;
use ambre_chrome::commands::Reach;
use ambre_core::ThreadState;
use leptos::prelude::*;

use crate::message::CellThread;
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
    let post = move || {
        let text = draft.get_untracked();
        draft.set(String::new());
        on_comment.run(CommentIntent::Add { text });
    };
    view! {
        <div class="ambre-trame-comments">
            <For
                each=move || shown.get()
                key=|thread| (thread.id.clone(), thread.state, thread.replies.len())
                children=move |thread| thread_card(thread, on_comment)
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
fn thread_card(thread: CellThread, on_comment: Callback<CommentIntent>) -> impl IntoView {
    let id = thread.id.clone();
    let reply = RwSignal::new(String::new());
    let answer = {
        let id = id.clone();
        Callback::new(move |()| {
            let text = reply.get_untracked();
            reply.set(String::new());
            on_comment.run(CommentIntent::Reply {
                thread: id.clone(),
                text,
            });
        })
    };
    let (flip, flip_label) = match thread.state {
        ThreadState::Open => (ThreadState::Resolved, ambre_commands::tr!("Resolve")),
        ThreadState::Resolved => (ThreadState::Open, ambre_commands::tr!("Reopen")),
    };
    let resolved = (thread.state == ThreadState::Resolved).then_some("true");
    let replies = thread
        .replies
        .iter()
        .map(|r| {
            let author = r
                .author
                .as_ref()
                .map(|name| name.as_str().to_owned())
                .unwrap_or_default();
            view! {
                <div class="ambre-trame-comment-reply">
                    <span class="ambre-trame-comment-author">{author}</span>
                    <p class="ambre-trame-comment-text">{r.text.clone()}</p>
                </div>
            }
        })
        .collect_view();
    let set_state = {
        let id = id.clone();
        Callback::new(move |()| {
            on_comment.run(CommentIntent::SetState {
                thread: id.clone(),
                state: flip,
            });
        })
    };
    let delete =
        Callback::new(move |()| on_comment.run(CommentIntent::Delete { thread: id.clone() }));
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ambre_chrome::typed_key(&ev) == "Enter" {
            ev.prevent_default();
            answer.run(());
        }
    };
    view! {
        <div
            class="ambre-trame-comment-thread"
            data-resolved=resolved
            data-reach=Reach::Property(crate::ui::panel::COMMENT_THREAD).marker()
        >
            {replies}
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
                        class="ambre-kit-button ambre-trame-comment-send"
                        disabled=move || reply.with(|text| text.trim().is_empty())
                        on:click=move |_| answer.run(())
                    >
                        {ambre_commands::tr!("Send")}
                    </button>
                    <button class="ambre-kit-button ambre-trame-comment-state" on:click=move |_| set_state.run(())>
                        {flip_label}
                    </button>
                    <button class="ambre-kit-button ambre-trame-comment-delete" on:click=move |_| delete.run(())>
                        {ambre_commands::tr!("Delete")}
                    </button>
                </div>
            </ambre_chrome::WriterOnly>
        </div>
    }
}
