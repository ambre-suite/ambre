//! The trash of the user: the place of the home that lists it, and the one
//! path each ask takes. It shows what the launcher makes of an answer. The
//! rules live in `crate::trash`, as plain state and plain functions.

use super::menu::{Entry, LOSES, menu_frame, more_button};
use super::row::Doubt;
use super::*;
use crate::outbox::ShellOutbox;
use crate::trash::{self, Ask, Follow, Held, Trash, Urgency};
use ambre_bus::{DocumentSummary, SendOutcome, TrashAct};
use ambre_chrome::{ToastAction, ToastKind, Toasts};
use ambre_logic::app::UiEvent;

/// Send `ask`, and keep what its answer needs. A refused send changes nothing
/// on the page (`BUS-018`).
pub(crate) fn send(trash: RwSignal<Trash>, to_logic: &ShellOutbox, ask: Ask) -> SendOutcome {
    let id = ambre_bus::next_request();
    let sent = to_logic.send(ask.command(id));
    if sent.accepted() {
        let mut spent = Vec::new();
        trash.update(|t| {
            spent = t.spent(&ask);
            t.asked(id, ask);
        });
        for toast in spent {
            toast.dismiss();
        }
    }
    sent
}

/// Tell the trash of `ev`, and do what its answer calls for. A view of the
/// trash draws again only when `ev` answers something the page asked.
pub(crate) fn hear(state: HomeState, toasts: Toasts, to_logic: &ShellOutbox, ev: &UiEvent) {
    let mut next = Vec::new();
    state.trash.maybe_update(|trash| {
        let asked = trash.awaits(ev);
        next = trash.answer(ev);
        asked
    });
    for step in next {
        follow(state, toasts, to_logic, step);
    }
}

/// Do what an answer calls for: read a list again, or say what happened with
/// the one action it leaves (`CHROME-657`, `CHROME-664`).
fn follow(state: HomeState, toasts: Toasts, to_logic: &ShellOutbox, next: Follow) {
    match next {
        Follow::ListDocuments => {
            let _ = to_logic.send(crate::switchboard::list_documents());
        }
        Follow::ListTrash => {
            let _ = send(state.trash, to_logic, Ask::Trash(TrashAct::List));
        }
        Follow::Deleted { document_id, text } => {
            offer_undo(state, toasts, to_logic, document_id, text);
        }
        Follow::Copied {
            document_id,
            doc_type,
            text,
        } => drop(toasts.raise_with_action(
            ToastKind::Success,
            text,
            ToastAction {
                label: ambre_chrome::commands::tr!("Open").to_owned(),
                run: Callback::new(move |()| {
                    if let Some(open) = state.opener.get_value() {
                        open.run((doc_type, document_id));
                    }
                }),
            },
        )),
        Follow::NotCopied(text) => toasts.warning(text),
    }
}

/// Say `text` of `document_id`, which went to the trash, beside the one press
/// that takes it back.
pub(crate) fn offer_undo(
    state: HomeState,
    toasts: Toasts,
    to_logic: &ShellOutbox,
    document_id: Id<Document>,
    text: String,
) {
    let to_logic = StoredValue::new_local(to_logic.clone());
    let toast = toasts.raise_with_action(
        ToastKind::Info,
        text,
        ToastAction {
            label: ambre_chrome::commands::tr!("Undo").to_owned(),
            run: Callback::new(move |()| {
                to_logic.with_value(|outbox| {
                    let back = TrashAct::Restore(document_id);
                    let _ = send(state.trash, outbox, Ask::Trash(back));
                });
            }),
        },
    );
    state
        .trash
        .update_untracked(|t| t.offers(document_id, toast));
}

impl Rows {
    /// Send `ask` from the home.
    pub(super) fn ask(self, ask: Ask) -> SendOutcome {
        self.to_logic
            .with_value(|outbox| send(self.trash, outbox, ask))
    }

    /// Show the trash, and read it again: another device may have changed it.
    pub(super) fn open_trash(self) {
        self.place.set(Place::Trash);
        let _ = self.ask(Ask::Trash(TrashAct::List));
    }
}

/// An element of the trash that only holds `inside`. Every one of them is one
/// view type, since each new type costs Main about 1.5 KB.
fn plain(tag: &'static str, class: &'static str, inside: Vec<AnyView>) -> AnyView {
    told(tag, class, Told::Plainly, inside)
}

/// What a screen reader makes of an element.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Told {
    /// Its text, when the reader reaches it.
    Plainly,
    /// Its text, at once.
    AtOnce(&'static str),
    /// Nothing: the rows say it.
    Never,
}

fn told(tag: &'static str, class: &'static str, told: Told, inside: Vec<AnyView>) -> AnyView {
    let role = match told {
        Told::AtOnce(role) => Some(role),
        Told::Plainly | Told::Never => None,
    };
    leptos::tachys::html::element::custom(tag)
        .class(class)
        .role(role)
        .aria_hidden((told == Told::Never).then_some("true"))
        .child(inside)
        .into_any()
}

/// A button of the trash, which waits for the network.
fn button(
    rows: Rows,
    class: &'static str,
    label: Option<ComposedName>,
    words: &'static str,
    run: Callback<()>,
) -> AnyView {
    view! {
        <button
            r#type="button"
            class=class
            disabled=move || rows.link() == Network::Down
            aria-label=label.map(|name| name.accessible_name(words))
            on:click=move |_| run.run(())
        >
            {words}
        </button>
    }
    .into_any()
}

/// The trash: how long a document waits and the space the trash holds, then
/// one row per document, the latest deleted first (`CHROME-659`).
pub(super) fn trash_place(rows: Rows) -> AnyView {
    (move || rows.trash.with(|held| shown(rows, held))).into_any()
}

/// What the place shows of `held`.
fn shown(rows: Rows, held: &Trash) -> AnyView {
    let docs = match held.held() {
        Held::Unread => return super::screen::waiting_rows(),
        Held::Failed => {
            let words = ambre_chrome::commands::tr!("The trash did not load.");
            let retry = Callback::new(move |()| rows.open_trash());
            return told(
                "div",
                "ambre-home-nores",
                Told::AtOnce("alert"),
                vec![
                    plain("h2", "", vec![words.into_any()]),
                    button(
                        rows,
                        "ambre-home-btn",
                        None,
                        ambre_chrome::commands::tr!("Retry"),
                        retry,
                    ),
                ],
            );
        }
        Held::Listed(docs) => docs,
    };
    if docs.is_empty() {
        return told(
            "div",
            "ambre-home-nores",
            Told::AtOnce("status"),
            vec![
                view! { <Icon icon=icondata::LuTrash2 /> }.into_any(),
                plain(
                    "h2",
                    "",
                    vec![ambre_chrome::commands::tr!("The trash is empty.").into_any()],
                ),
                plain(
                    "p",
                    "",
                    vec![
                        ambre_chrome::commands::trf!(
                            "A document you delete waits here for {} days. You can restore it whole until then.",
                            trash::delay_days().get()
                        )
                        .into_any(),
                    ],
                ),
            ],
        );
    }
    let empty = Callback::new(move |()| rows.doubt.set(Some(Doubt::Empty)));
    let heads = [
        ("", ""),
        ("", ambre_chrome::commands::tr!("Name")),
        ("", ambre_chrome::commands::tr!("Kind")),
        ("", ambre_chrome::commands::tr!("Deleted")),
        ("", ambre_chrome::commands::tr!("Time left")),
        ("ambre-trash-size", ambre_chrome::commands::tr!("Size")),
    ];
    let heads = heads
        .map(|(class, words)| plain("span", class, vec![words.into_any()]))
        .into();
    let title = plain(
        "div",
        "ambre-home-mhead",
        vec![
            plain("h1", "", vec![Place::Trash.title().into_any()]),
            plain(
                "span",
                "ambre-home-mcount",
                vec![trash::counted(held).into_any()],
            ),
        ],
    );
    plain(
        "div",
        "",
        vec![
            plain(
                "div",
                "ambre-trash-top",
                vec![
                    title,
                    plain("p", "", vec![trash::lead(held).into_any()]),
                    button(
                        rows,
                        "ambre-home-btn ambre-trash-empty",
                        None,
                        ambre_chrome::commands::tr!("Empty the trash..."),
                        empty,
                    ),
                ],
            ),
            told("div", "ambre-home-cols ambre-trash-row", Told::Never, heads),
            plain(
                "ul",
                "ambre-home-list",
                docs.iter().map(|doc| trash_row(rows, doc)).collect(),
            ),
        ],
    )
}

/// One document of the trash: its kind, the day of its delete, the time it has
/// left and its size. Restore shows on the row, and the menu holds the final
/// erasure too (`CHROME-660`). The name is no link: nothing in the trash opens.
fn trash_row(rows: Rows, doc: &DocumentSummary) -> AnyView {
    let id = doc.document_id;
    let kind = doc.doc_type;
    let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
    let name = ComposedName::or_placeholder(doc.name.as_ref());
    let (left, urgency) = trash::time_left(doc, now);
    let left_class = match urgency {
        Urgency::Soon => "ambre-trash-left ambre-trash-soon",
        Urgency::Later => "ambre-trash-left",
    };
    let name_class = match &doc.name {
        Some(name) if !ambre_core::name_is_empty(name) => "ambre-home-name",
        _ => "ambre-home-name ambre-home-untitled",
    };
    let size = doc.trashed.and_then(|t| t.stored).map(crate::limits::size);
    let restore = Callback::new(move |()| {
        let _ = rows.ask(Ask::Trash(TrashAct::Restore(id)));
    });
    let line = [
        ("ambre-home-kindlabel", kind.generic_label().to_owned()),
        ("ambre-trash-on", trash::deleted_on(doc, now)),
        (left_class, left),
        ("ambre-trash-size", size.unwrap_or_default()),
    ]
    .map(|(class, words)| plain("span", class, vec![words.into_any()]));
    let cells = vec![
        tile(kind).into_any(),
        plain(
            "span",
            name_class,
            vec![name.clone().into_view().into_any()],
        ),
        plain("span", "ambre-home-line2", line.into()),
        button(
            rows,
            "ambre-home-btn ambre-trash-restore",
            Some(name.clone()),
            restore_words(),
            restore,
        ),
        more_button(rows, id, name.clone(), None),
        (move || {
            (rows.menu_for.get() == Some(id)).then(|| trash_menu(rows, id, kind, &name, restore))
        })
        .into_any(),
    ];
    plain("li", "ambre-home-row ambre-trash-row", cells)
}

/// The menu of a row of the trash: Restore, then the final erasure, which
/// asks first (`CHROME-041`).
fn trash_menu(
    rows: Rows,
    id: Id<Document>,
    kind: DocType,
    name: &ComposedName,
    restore: Callback<()>,
) -> AnyView {
    let waits = untrack(|| rows.link()) == Network::Down;
    let doubt = Doubt::Erase(id, name.clone());
    let entries = vec![
        Entry {
            icon: icondata::LuUndo2,
            words: restore_words(),
            class: "ambre-menu-item",
            waits,
            parts: false,
            run: restore,
        },
        Entry {
            icon: icondata::LuTrash2,
            words: ambre_chrome::commands::tr!("Delete for ever..."),
            class: LOSES,
            waits,
            parts: true,
            run: Callback::new(move |()| rows.doubt.set(Some(doubt.clone()))),
        },
    ];
    menu_frame(rows, id, kind, name.clone(), entries, Vec::new())
}

/// The word of the control that takes a document out of the trash.
pub(crate) fn restore_words() -> &'static str {
    ambre_chrome::commands::tr!("Restore")
}
