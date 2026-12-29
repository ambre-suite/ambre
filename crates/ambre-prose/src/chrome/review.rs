//! The Review view of the context panel
//! (`features/ambre-spec-prose-comments.md section 4`): the suggested
//! changes, then each thread in the order of the text.
//!
//! Every press leaves as a `ReviewMsg`. What it does is in `ui::review`,
//! which holds no Leptos type.

use ambre_chrome::{
    ActionFlow, ChoiceView, For, IconButton, IconLook, PanelContent, PanelSection, PhoneSheet,
    Pressed, SegmentBar, WriterOnly,
};
use ambre_commands::Reach;
use ambre_core::id::{Comment, Id};
use ambre_core::index::Pos;
use leptos::prelude::*;

use super::ProseSignals;
use super::notes::{copy_text, text_button};
use crate::message::{CommentReply, ReplyOwner, Resolver};
use crate::ui::commands::SHOW_REVIEW;
use crate::ui::review;
use crate::ui::review::{CardAct, Erase, ReviewMsg, ReviewShown, ThreadList};

/// The button at the top of the panel and in the top bar of a phone. It
/// counts the open threads, and shows the review or hides it
/// (`PROSE-UI-663`).
pub(super) fn review_button(signals: ProseSignals) -> AnyView {
    let count = Memo::new(move |_| signals.review.with(|s| s.count(ThreadList::Open)));
    let shown = move || signals.review.with(|s| s.shown() == ReviewShown::Shown);
    let label = Signal::derive(move || match count.get() {
        none if none.is_zero() => ambre_commands::tr!("Review").to_owned(),
        open => ambre_commands::trn!(
            "Review: {count} open thread",
            "Review: {count} open threads",
            open.get()
        ),
    });
    let press = Callback::new(move |()| {
        signals.review_act(ReviewMsg::Toggle);
        if signals.review.with_untracked(|s| s.shown()) == ReviewShown::Shown {
            ambre_chrome::show_panel();
        }
    });
    view! {
        <IconButton
            look=IconLook::Ghost
            icon=icondata::LuMessageSquareText
            label=label
            pressed=Some(Signal::derive(move || Pressed::from_bool(shown())))
            reach=Some(Reach::Command(SHOW_REVIEW))
            on_press=press
            class="ambre-review-button"
        >
            <span class="ambre-review-count" aria-hidden="true">
                {move || Some(count.get()).filter(|open| !open.is_zero()).map(ambre_core::Count::get)}
            </span>
        </IconButton>
    }
    .into_any()
}

/// The panel with its review: `panel` while the review is closed, and the
/// changes and the threads in its place while it shows. A reader gets it too.
pub(super) fn over(signals: ProseSignals, panel: PanelContent) -> PanelContent {
    let shown = Memo::new(move |_| signals.review.with(|s| s.shown() == ReviewShown::Shown));
    // A closed sheet closes its review, so the next opener of the sheet of a
    // phone finds the sections it asks for.
    Effect::new(move |open: Option<bool>| {
        let now = signals.sheet.get() != PhoneSheet::Closed;
        if open == Some(true) && !now {
            signals.review_act(ReviewMsg::Close);
        }
        now
    });
    let decided = Memo::new(move |_| signals.review.with(|s| s.is_decided()));
    let threads = Memo::new(move |_| signals.review.with(|s| s.has_threads()));
    let changes = Memo::new(move |_| signals.review.with(|s| s.changes()));
    let people = Memo::new(move |_| signals.review.with(|s| s.people()));
    let sections = move || {
        let changed = (!changes.get().is_zero()).then(|| {
            let label = ambre_commands::tr!("Suggested changes");
            let body = move || changes_section(signals);
            PanelSection::new(review::REVIEW_CHANGES, label, icondata::LuFilePen, body)
                .with_tally(Signal::derive(move || changes.get().get().to_string()))
        });
        let done = decided
            .get()
            .then(|| PanelSection::bare(review::REVIEW_DONE, nothing_section));
        let listed = threads.get().then(|| {
            let label = ambre_commands::tr!("Threads");
            let body = move || threads_section(signals);
            PanelSection::new(
                review::REVIEW_THREADS,
                label,
                icondata::LuMessageSquareText,
                body,
            )
        });
        [changed, done, listed].into_iter().flatten().collect()
    };
    PanelContent {
        title: Signal::derive(move || match shown.get() {
            true => ambre_commands::tr!("Review").to_owned(),
            false => panel.title.get(),
        }),
        subtitle: Signal::derive(move || match shown.get() {
            true => match people.get() {
                none if none.is_zero() => String::new(),
                people => ambre_commands::trn!("{count} person", "{count} people", people.get()),
            },
            false => panel.subtitle.get(),
        }),
        sections: Signal::derive(move || match shown.get() {
            true => sections(),
            false => panel.sections.get(),
        }),
        aside: Some(Callback::new(move |()| review_button(signals))),
    }
}

/// The two actions on every suggested change (`PROSE-UI-664`).
pub(super) fn changes_section(signals: ProseSignals) -> AnyView {
    let act = move |msg: fn() -> ReviewMsg| Callback::new(move |()| signals.review_act(msg()));
    let access = ambre_chrome::PageAccess::here();
    (move || match access.writing() {
        ambre_chrome::Writing::ReadOnly => view! {
            <p class="ambre-review-line">{ambre_commands::tr!("An editor accepts or rejects them.")}</p>
        }
        .into_any(),
        ambre_chrome::Writing::Allowed => view! {
            <ActionFlow>
                {text_button(ambre_commands::tr!("Accept all"), None, act(|| ReviewMsg::AcceptAll))}
                {text_button(ambre_commands::tr!("Reject all"), None, act(|| ReviewMsg::RejectAll))}
            </ActionFlow>
        }
        .into_any(),
    })
    .into_any()
}

/// What the view shows once nothing waits for a decision.
pub(super) fn nothing_section() -> AnyView {
    view! {
        <p class="ambre-review-line">
            <strong>{ambre_commands::tr!("Nothing to review")}</strong>
            {ambre_commands::tr!("Every change is decided, and no thread is open.")}
        </p>
    }
    .into_any()
}

/// The three lists of threads, and the texts that were not posted.
pub(super) fn threads_section(signals: ProseSignals) -> AnyView {
    let counts = Memo::new(move |_| {
        signals
            .review
            .with(|s| ThreadList::ALL.map(|list| s.count(list)))
    });
    let list = Memo::new(move |_| signals.review.with(|s| s.list()));
    let selected = Signal::derive(move || {
        ThreadList::ALL
            .iter()
            .position(|one| *one == list.get())
            .map(Pos::from_usize)
    });
    let pick = Callback::new(move |at: Pos<ambre_chrome::ChoiceRow>| {
        if let Some(list) = at.to_index().and_then(|at| ThreadList::ALL.get(at)) {
            signals.review_act(ReviewMsg::Pick(*list));
        }
    });
    let tabs = move || {
        let choices = ThreadList::ALL
            .iter()
            .zip(counts.get())
            .map(|(list, count)| {
                ChoiceView::text(format!("{} {count}", tab_name(*list), count = count.get()))
            })
            .collect::<Vec<_>>();
        view! { <SegmentBar label=ambre_commands::tr!("Threads") choices=choices selected=selected on_pick=pick /> }
    };
    let ids = move || {
        signals.review.with(|s| {
            s.listed(s.list())
                .map(|thread| thread.comment_id)
                .collect::<Vec<_>>()
        })
    };
    view! {
        <div class="ambre-review">
            {tabs}
            {kept(signals)}
            <For each=ids key=|id| *id children=move |id| thread_card(id, signals) />
        </div>
    }
    .into_any()
}

fn tab_name(list: ThreadList) -> &'static str {
    match list {
        ThreadList::Open => ambre_commands::tr!(ctxt = "threads", "Open"),
        ThreadList::Resolved => ambre_commands::tr!("Resolved"),
        ThreadList::Lost => ambre_commands::tr!("Text deleted"),
    }
}

/// The texts that were not posted, each with a copy (`PROSE-UI-232`).
fn kept(signals: ProseSignals) -> AnyView {
    let kept = Memo::new(move |_| signals.review.with(|s| s.kept().to_vec()));
    let row = move |lost: review::KeptReply| {
        let (words, read) = (lost.text.clone(), lost.clone());
        view! {
            <div class="ambre-review-ask" role="status">
                <p>{lost.why.notice()}</p>
                <p class="ambre-review-text">{lost.text}</p>
                <ActionFlow>
                    {text_button(ambre_commands::tr!("Copy"), None, Callback::new(move |()| copy_text(&words)))}
                    {text_button(
                        ambre_commands::tr!("Dismiss"),
                        None,
                        Callback::new(move |()| signals.review_act(ReviewMsg::Dismiss(read.clone()))),
                    )}
                </ActionFlow>
            </div>
        }
    };
    (move || kept.get().into_iter().map(row).collect_view()).into_any()
}

/// One thread. The card is keyed by its thread, and each part reads the
/// state on its own. So a new reply keeps the field and its focus
/// (`PROSE-UI-231`).
fn thread_card(id: Id<Comment>, signals: ProseSignals) -> AnyView {
    let thread = Memo::new(move |_| signals.review.with(|s| s.thread(id).cloned()));
    let act = Memo::new(move |_| signals.review.with(|s| s.act(id)));
    let list = Memo::new(move |_| thread.with(|t| t.as_ref().map(ThreadList::of)));
    let current = move || signals.review.with(|s| s.is_current(id));
    let messages = move || {
        let act = act.get();
        thread.with(|thread| {
            thread
                .iter()
                .flat_map(|thread| &thread.replies)
                .zip(std::iter::once(Place::Head).chain(std::iter::repeat(Place::After)))
                .map(|(reply, place)| message(id, reply, place, act, signals))
                .collect_view()
        })
    };
    // Escape closes what the card asks, and leaves the page alone.
    let on_key = move |ev: web_sys::KeyboardEvent| {
        if ambre_chrome::typed_key(&ev) == "Escape" && act.with_untracked(Option::is_some) {
            ev.stop_propagation();
            signals.review_act(ReviewMsg::Cancel);
        }
    };
    view! {
        <div class="ambre-review-thread" class:ambre-review-current=current on:keydown=on_key>
            {move || (list.get() == Some(ThreadList::Lost)).then(|| view! {
                <p class="ambre-review-line">{ambre_commands::tr!("The commented text was deleted")}</p>
            })}
            {messages}
            {move || thread.with(|thread| {
                let resolver = thread.as_ref()?.resolver.as_ref()?;
                let line = match resolver {
                    Resolver::Me => ambre_commands::tr!("Resolved by you").to_owned(),
                    Resolver::Another(name) => {
                        ambre_commands::trf!("Resolved by {name}", name = name.as_str())
                    }
                };
                Some(view! { <p class="ambre-review-line">{line}</p> })
            })}
            {move || (act.get() == Some(CardAct::Ask(Erase::Thread))).then(|| {
                ask(ambre_commands::tr!("Delete this thread? It does not come back."), signals)
            })}
            <WriterOnly>{move || list.get().map(|list| foot(id, list, signals))}</WriterOnly>
        </div>
    }
    .into_any()
}

/// Where a message stands in its thread. The deletion of the head deletes
/// the thread (`PROSE-FEAT-081`), so its menu offers that alone.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Head,
    After,
}

/// One message: who wrote it, its day, its words, and its menu.
fn message(
    id: Id<Comment>,
    message: &CommentReply,
    place: Place,
    act: Option<CardAct>,
    signals: ProseSignals,
) -> AnyView {
    let reply = message.reply_id;
    let mine = message.owner == ReplyOwner::Me;
    let who = match message.owner {
        ReplyOwner::Me => ambre_commands::tr!("You").to_owned(),
        ReplyOwner::Another => message
            .author
            .as_ref()
            .map(|name| name.as_str().to_owned())
            .unwrap_or_default(),
    };
    let day = ambre_chrome::day_of(message.created_at)
        .unwrap_or_else(|| ambre_commands::tr!("today").to_owned());
    // A corrected message says so, and keeps no earlier text (`PROSE-UI-684`).
    let edited = message.edited_at.map(|_| {
        view! { <small class="ambre-review-edited">{ambre_commands::tr!("edited")}</small> }
    });
    let head = view! {
        <span class="ambre-review-who">{who}<small>{day}</small>{edited}</span>
    };
    if act == Some(CardAct::Edit(reply)) {
        return view! { <div class="ambre-review-message">{head}{edit_field(signals)}</div> }
            .into_any();
    }
    let does = move |msg: ReviewMsg| Callback::new(move |()| signals.review_act(msg.clone()));
    let menu = (act == Some(CardAct::Menu(reply))).then(|| {
        view! {
            <div class="ambre-review-menu">
                {mine.then(|| {
                    let edit = Callback::new(move |()| {
                        signals.review_act(ReviewMsg::Edit(id, reply));
                        focus_edit();
                    });
                    text_button(ambre_commands::tr!("Edit"), None, edit)
                })}
                {(mine && place == Place::After).then(|| {
                    let ask = ReviewMsg::Ask(id, Erase::Message(reply));
                    text_button(ambre_commands::tr!("Delete this message"), None, does(ask))
                })}
                {text_button(
                    ambre_commands::tr!("Delete the thread"),
                    None,
                    does(ReviewMsg::Ask(id, Erase::Thread)),
                )}
            </div>
        }
    });
    let asked = (act == Some(CardAct::Ask(Erase::Message(reply)))).then(|| {
        ask(
            ambre_commands::tr!("Delete this message? It does not come back."),
            signals,
        )
    });
    view! {
        <div class="ambre-review-message">
            <button r#type="button" class="ambre-review-words" on:click=move |_| signals.review_act(ReviewMsg::Focus(id))>
                {head}
                <span class="ambre-review-text">{message.text.clone()}</span>
            </button>
            <WriterOnly>
                <IconButton
                    look=IconLook::Ghost
                    icon=icondata::LuEllipsis
                    label=Signal::stored(ambre_commands::tr!("More").to_owned())
                    on_press=does(ReviewMsg::Menu(id, reply))
                />
            </WriterOnly>
            {menu}
            {asked}
        </div>
    }
    .into_any()
}

/// The one confirmation of a deletion, which no undo takes back
/// (`PROSE-UI-666`).
fn ask(words: &'static str, signals: ProseSignals) -> AnyView {
    let act = move |msg: fn() -> ReviewMsg| Callback::new(move |()| signals.review_act(msg()));
    view! {
        <div class="ambre-review-ask" role="group" aria-label=words>
            <p>{words}</p>
            <ActionFlow>
                {text_button(ambre_commands::tr!("Delete"), None, act(|| ReviewMsg::Erase))}
                {text_button(ambre_commands::tr!("Keep"), None, act(|| ReviewMsg::Cancel))}
            </ActionFlow>
        </div>
    }
    .into_any()
}

/// The class of the field an edit writes in.
const EDIT_FIELD: &str = "ambre-review-edit";

/// Put the keyboard in the field of an edit, once the card drew it.
fn focus_edit() {
    request_animation_frame(|| {
        let field = document()
            .query_selector(&format!(".{EDIT_FIELD} input"))
            .ok()
            .flatten();
        if let Some(field) = field
            .and_then(|f| leptos::wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(f).ok())
        {
            let _ = field.focus();
        }
    });
}

/// The message as a field, with Save and Cancel.
fn edit_field(signals: ProseSignals) -> AnyView {
    let act = move |msg: fn() -> ReviewMsg| Callback::new(move |()| signals.review_act(msg()));
    view! {
        <div class=EDIT_FIELD>
            {text_field(
                ambre_commands::tr!("Edit the message"),
                Signal::derive(move || signals.review.with(|s| s.field().to_owned())),
                Callback::new(move |text| signals.review_act(ReviewMsg::EditText(text))),
                act(|| ReviewMsg::Save),
            )}
            <ActionFlow>
                {text_button(ambre_commands::tr!("Save"), None, act(|| ReviewMsg::Save))}
                {text_button(ambre_commands::tr!("Cancel"), None, act(|| ReviewMsg::Cancel))}
            </ActionFlow>
        </div>
    }
    .into_any()
}

/// A field of one line, which Enter posts.
fn text_field(
    label: &'static str,
    value: Signal<String>,
    on_text: Callback<String>,
    on_enter: Callback<()>,
) -> AnyView {
    view! {
        <input
            type="text"
            class="ambre-kit-text"
            aria-label=label
            placeholder=label
            prop:value=move || value.get()
            on:input=move |ev| on_text.run(event_target_value(&ev))
            on:keydown=move |ev: web_sys::KeyboardEvent| {
                if ambre_chrome::typed_key(&ev) == "Enter" {
                    ev.prevent_default();
                    on_enter.run(());
                }
            }
        />
    }
    .into_any()
}

/// What a user who writes does with the thread, by its list.
fn foot(id: Id<Comment>, list: ThreadList, signals: ProseSignals) -> AnyView {
    let button = move |label: &'static str, msg: ReviewMsg| {
        text_button(
            label,
            None,
            Callback::new(move |()| signals.review_act(msg.clone())),
        )
    };
    match list {
        ThreadList::Open => {
            let draft = Signal::derive(move || signals.review.with(|s| s.draft(id).to_owned()));
            let post = Callback::new(move |()| signals.review_act(ReviewMsg::Post(id)));
            let typed = Memo::new(move |_| !draft.with(|text| text.trim().is_empty()));
            view! {
                {text_field(
                    ambre_commands::tr!("Reply"),
                    draft,
                    Callback::new(move |text| signals.review_act(ReviewMsg::Draft(id, text))),
                    post,
                )}
                <ActionFlow>
                    {move || typed.get().then(|| button(ambre_commands::tr!("Send"), ReviewMsg::Post(id)))}
                    {button(ambre_commands::tr!("Resolve"), ReviewMsg::Resolve(id))}
                </ActionFlow>
            }
            .into_any()
        }
        ThreadList::Resolved => view! {
            <ActionFlow>{button(ambre_commands::tr!("Reopen"), ReviewMsg::Reopen(id))}</ActionFlow>
        }
        .into_any(),
        ThreadList::Lost => view! {
            <ActionFlow>
                {button(ambre_commands::tr!("Resolve"), ReviewMsg::Resolve(id))}
                {button(ambre_commands::tr!("Delete the thread"), ReviewMsg::Ask(id, Erase::Thread))}
            </ActionFlow>
        }
        .into_any(),
    }
}
