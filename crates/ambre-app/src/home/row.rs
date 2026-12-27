//! A row of the list of the home: its details, its sharing, its menu, its
//! rename and the confirmation of what no undo gives back.

use super::menu::{Entry, LOSES, menu_frame, more_button};
use super::*;
use crate::trash::{Ask, copy_name};
use ambre_bus::TrashAct;

/// The list: the heads of its columns, then one row per document under the
/// heading of its band. Every row stays in the page (`CHROME-535`). A row
/// keeps its nodes while its document, its band and its view stay.
pub(super) fn list(rows: Rows, arranged: Memo<Vec<doc_list::Row>>) -> impl IntoView {
    let shared = move || rows.place.get() == Place::Shared && rows.query.with(String::is_empty);
    let keyed = move || {
        let shown = if shared() {
            Shown::Shared
        } else {
            Shown::Every
        };
        arranged.with(|found| {
            found
                .iter()
                .map(|row| (row.clone(), shown))
                .collect::<Vec<_>>()
        })
    };
    view! {
        <div class="ambre-home-cols" class:ambre-home-list-expiring=move || rows.limits.with(|l| l.retention.is_some()) aria-hidden="true">
            <span></span>
            <span>{ambre_chrome::commands::tr!("Name")}</span>
            <span>{move || if shared() { ambre_chrome::commands::tr!("Shared by") } else { ambre_chrome::commands::tr!("Sharing") }}</span>
            <span>{ambre_chrome::commands::tr!("Edited")}</span>
            <span>{move || rows.limits.with(|l| l.retention.is_some()).then(|| ambre_chrome::commands::tr!("Expires"))}</span>
            <span></span>
        </div>
        <ul class="ambre-home-list" class:ambre-home-list-expiring=move || rows.limits.with(|l| l.retention.is_some())>
            <For
                each=keyed
                key=|(row, shown)| (row.doc.document_id, row.doc.name.clone(), row.doc.updated_at, row.opens, *shown)
                children=move |(row, shown): (doc_list::Row, Shown)| {
                    let heading = row.opens.map(|band: Recency| view! {
                        <li role="presentation"><h2 class="ambre-home-band">{band.heading()}</h2></li>
                    });
                    (heading, list_row(rows, row.doc, shown))
                }
            />
        </ul>
    }
}

/// Whether the rows show the view of the documents shared with the user,
/// which gives the owner and the role in their middle column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Shown {
    Every,
    Shared,
}

/// The words the accessible name of a row reads after its name
/// (`CHROME-515`). These are its kind label and its last write, then the
/// owner, the members or the role it shows.
pub(super) fn row_details(doc: &DocItem, owner: Option<&str>, shared: Shown) -> String {
    let mut parts = vec![
        doc.doc_type.generic_label().to_owned(),
        ambre_chrome::commands::trf!("edited {}", rel_time(doc.updated_at)),
    ];
    if doc.role != Role::Owner {
        if let Some(owner) = owner {
            parts.push(ambre_chrome::commands::trf!("shared by {}", owner));
        }
    } else if doc.member_count.is_shared() {
        parts.push(ambre_chrome::commands::trf!(
            "shared with {}",
            doc.member_count.get().saturating_sub(1)
        ));
    }
    if shared == Shown::Shared {
        parts.push(role_word(doc.role).to_owned());
    }
    parts.join(", ")
}

/// The word of the role of the user, in Shared with me (`CHROME-513`).
pub(super) fn role_word(role: Role) -> &'static str {
    match role {
        Role::Owner => ambre_chrome::commands::tr!("Owner"),
        Role::Editor => ambre_chrome::commands::tr!("Editor"),
        Role::Viewer | Role::Admin | Role::Member => {
            ambre_chrome::commands::tr!("Viewer")
        }
    }
}

/// How long a press must hold to open the menu of a row on a touch screen.
pub(super) const LONG_PRESS: ambre_core::TimeSpan<ambre_core::Ms> = ambre_core::TimeSpan::new(500);

/// One row: the kind tile, the name as a link, the sharing, the last write
/// and the More control. The More control takes no stop of the Tab key: the
/// row takes one, on its name (`CHROME-517`).
pub(super) fn list_row(rows: Rows, doc: DocItem, shared: Shown) -> impl IntoView {
    let id = doc.document_id;
    let kind = doc.doc_type;
    let path = crate::route::doc_path(kind, id);
    // The owner's name arrives once the relay answers (`CHROME-538`), so the
    // row reads it again then.
    let owner = doc.owner;
    let owner_name = move || {
        rows.owners
            .with(|o| o.name_of(owner).map(|n| n.as_str().to_owned()))
    };
    let label = {
        let doc = doc.clone();
        move || {
            let mut details = row_details(&doc, owner_name().as_deref(), shared);
            if rows.reach(id) == Reach::NeedsNetwork {
                details.push_str(ambre_chrome::commands::tr!(", needs the network"));
            }
            ComposedName::or_placeholder(doc.name.as_ref()).accessible_name(&details)
        }
    };
    let open = Callback::new(move |()| rows.menu_for.set(Some(id)));
    let navigate = use_navigate();
    let on_name = move |ev: web_sys::MouseEvent| {
        // A modified click is the browser's: a new tab, for example
        // (`CHROME-514`).
        let modified =
            ev.button() != 0 || ev.ctrl_key() || ev.meta_key() || ev.shift_key() || ev.alt_key();
        // A row this device holds no copy of opens nothing while the link
        // is down (`CHROME-529`): the open would only fail.
        let away = untrack(|| rows.reach(id)) == Reach::NeedsNetwork;
        if !modified || away {
            ev.prevent_default();
        }
        if !modified && !away {
            crate::landing::open_document(&navigate, kind, id, rows.booted);
        }
    };
    let timer = StoredValue::new_local(None::<i32>);
    let cancel_press = move || {
        if let (Some(handle), Some(window)) = (timer.get_value(), web_sys::window()) {
            window.clear_timeout_with_handle(handle);
        }
        timer.set_value(None);
    };
    let on_pointerdown = move |ev: web_sys::PointerEvent| {
        if ev.pointer_type() != "touch" {
            return;
        }
        cancel_press();
        let fire = wasm_bindgen::closure::Closure::once_into_js(move || open.run(()));
        timer.set_value(web_sys::window().and_then(|w| {
            w.set_timeout_with_callback_and_timeout_and_arguments_0(
                fire.unchecked_ref(),
                LONG_PRESS.to_timer_i32(),
            )
            .ok()
        }));
    };
    let name_view = {
        let name = doc.name.clone();
        let query = rows.query;
        move || {
            let named = name.as_ref().filter(|n| !n.as_str().trim().is_empty());
            let Some(name) = named else {
                return view! { <span class="ambre-home-untitled">{ComposedName::or_placeholder(None).into_view()}</span> }.into_any();
            };
            match query.with(|q| {
                doc_list::marked(name.as_str(), q)
                    .map(|m| (m.before.to_owned(), m.hit.to_owned(), m.after.to_owned()))
            }) {
                Some((before, hit, after)) => {
                    view! { {before}<mark>{hit}</mark>{after} }.into_any()
                }
                None => name.as_str().to_owned().into_any(),
            }
        }
    };
    let sharing = {
        let doc = doc.clone();
        move || sharing_view(&doc, owner_name(), shared)
    };
    let menu_open = move || rows.menu_for.get() == Some(id);
    view! {
        <li
            class="ambre-home-row"
            class:ambre-home-hl=menu_open
            class:ambre-home-away=move || rows.reach(id) == Reach::NeedsNetwork
            on:contextmenu=move |ev| {
                ev.prevent_default();
                open.run(());
            }
            on:pointerdown=on_pointerdown
            on:pointerup=move |_| cancel_press()
            on:pointercancel=move |_| cancel_press()
            on:pointerleave=move |_| cancel_press()
        >
            {tile(kind)}
            <Show
                when=move || rows.renaming.get() == Some(id)
                fallback=move || view! {
                    <a
                        class="ambre-home-name"
                        href=path.clone()
                        rel="external"
                        aria-label=label.clone()
                        on:click=on_name.clone()
                        on:keydown=move |ev| {
                            // `Shift+F10` opens the menu, as on the content
                            // (`CHROME-516`).
                            if ev.shift_key() && ambre_chrome::typed_key(&ev) == "F10" {
                                ev.prevent_default();
                                open.run(());
                            }
                        }
                    >
                        {name_view.clone()}
                    </a>
                }
            >
                {rename_field(rows, id)}
            </Show>
            <span class="ambre-home-line2">
                <span class="ambre-home-kindlabel">{kind.generic_label()}</span>
                <span class="ambre-home-meta ambre-home-sharing">{sharing}</span>
                <span class="ambre-home-meta ambre-home-edited" class:ambre-home-net=move || rows.reach(id) == Reach::NeedsNetwork>
                    {move || if rows.reach(id) == Reach::NeedsNetwork {
                        view! {
                            <Icon icon=icondata::LuCloudOff />
                            {ambre_chrome::commands::tr!("Needs the network")}
                        }
                        .into_any()
                    } else {
                        rel_time(doc.updated_at).into_any()
                    }}
                </span>
                {expiry_chip(rows, doc.expires_at)}
            </span>
            {more_button(rows, id, ComposedName::or_placeholder(doc.name.as_ref()), Some("-1"))}
            <Show when=menu_open>
                {row_menu(rows, doc.clone())}
            </Show>
        </li>
    }
}

/// The expiry of a row: the date the relay deletes its document, and inside
/// the warning window the days left in the accent colour (`CHROME-488`).
/// No retention, no chip (`CHROME-586`).
fn expiry_chip(rows: Rows, expires_at: Option<Instant<Relayed>>) -> impl IntoView {
    move || {
        let retention = rows.limits.with(|l| l.retention)?;
        Some(crate::limits::chip_view(
            expires_at?,
            retention,
            crate::limits::ChipPlace::Row,
        ))
    }
}

/// The middle column of a row. It gives the member count of a document the
/// user owns, and Shared by and the owner's name otherwise (`CHROME-538`).
/// Shared with me gives the owner and the role of the user (`CHROME-513`).
pub(super) fn sharing_view(
    doc: &DocItem,
    owner: Option<String>,
    shared: Shown,
) -> impl IntoView + use<> {
    if doc.role != Role::Owner {
        let owner = owner.unwrap_or_default();
        return if shared == Shown::Shared {
            view! {
                <span class="ambre-home-owner">{owner}</span>
                <span class="ambre-home-role">{role_word(doc.role)}</span>
            }
            .into_any()
        } else {
            view! {
                <span class="ambre-home-owner">
                    {(!owner.is_empty()).then(|| ambre_chrome::commands::trf!("Shared by {}", owner))}
                </span>
            }
            .into_any()
        };
    }
    if doc.member_count.is_shared() {
        let count = doc.member_count.get();
        view! {
            <Icon icon=icondata::LuUsers />
            <span>{count}</span>
            <span class="ambre-home-phone">{ambre_chrome::commands::tr!(" members")}</span>
        }
        .into_any()
    } else {
        view! { <span class="ambre-home-alone">{ambre_chrome::commands::tr!("Only you")}</span> }
            .into_any()
    }
}

/// The menu of a row: Open, Open in a new tab, Rename, Duplicate, then Delete
/// or Leave, as the role allows (`CHROME-518`, `CHROME-540`, `CHROME-663`).
/// Offline, all but the opens show unavailable and say that they wait
/// for the network (`CHROME-530`, `CHROME-578`). Open and Open in a new tab
/// show unavailable too on a row that needs the network (`CHROME-529`). A
/// phone lays it out as a sheet.
pub(super) fn row_menu(rows: Rows, doc: DocItem) -> impl IntoView {
    let id = doc.document_id;
    let kind = doc.doc_type;
    let offline = untrack(|| rows.link()) == Network::Down;
    let away = untrack(|| rows.reach(id)) == Reach::NeedsNetwork;
    let navigate = use_navigate();
    let entries = doc_list::row_actions(doc.role)
        .into_iter()
        .map(|action| {
            let (icon, words, class) = match action {
                RowAction::Open => (
                    icondata::LuExternalLink,
                    ambre_chrome::commands::tr!("Open"),
                    "ambre-menu-item ambre-home-open",
                ),
                RowAction::OpenInNewTab => (
                    icondata::LuLink,
                    ambre_chrome::commands::tr!("Open in a new tab"),
                    "ambre-menu-item ambre-home-open-tab",
                ),
                RowAction::Rename => (
                    icondata::LuPencil,
                    ambre_chrome::commands::tr!("Rename"),
                    "ambre-menu-item ambre-home-rename",
                ),
                RowAction::Duplicate => (
                    icondata::LuCopy,
                    ambre_chrome::commands::tr!("Duplicate"),
                    "ambre-menu-item ambre-home-duplicate",
                ),
                RowAction::Delete => (
                    icondata::LuTrash2,
                    ambre_chrome::commands::tr!("Delete"),
                    LOSES,
                ),
                RowAction::Leave => (
                    icondata::LuLogOut,
                    ambre_chrome::commands::tr!("Leave..."),
                    "ambre-menu-item ambre-home-leave",
                ),
            };
            Entry {
                icon,
                words,
                class,
                // A rename, a copy, a delete and a leave wait for the network
                // (`CHROME-530`, `CHROME-540`, `CHROME-663`). An open of a
                // document this device holds no copy of would fail
                // (`CHROME-529`).
                waits: match action {
                    RowAction::Rename
                    | RowAction::Duplicate
                    | RowAction::Delete
                    | RowAction::Leave => offline,
                    RowAction::Open | RowAction::OpenInNewTab => away,
                },
                parts: matches!(action, RowAction::Delete | RowAction::Leave),
                run: Callback::new({
                    let navigate = navigate.clone();
                    let doc = doc.clone();
                    move |()| match action {
                        RowAction::Open => {
                            crate::landing::open_document(&navigate, kind, id, rows.booted)
                        }
                        RowAction::OpenInNewTab => {
                            if let Some(window) = web_sys::window() {
                                let _ = window.open_with_url_and_target(
                                    &crate::route::doc_path(kind, id),
                                    "_blank",
                                );
                            }
                        }
                        RowAction::Rename => rows.renaming.set(Some(id)),
                        RowAction::Duplicate => {
                            let _ = rows.ask(Ask::Copy {
                                source: id,
                                doc_type: kind,
                                name: copy_name(doc.name.as_ref()),
                            });
                        }
                        // One press: the trash keeps the document, and the
                        // toast offers the undo (`CHROME-657`). The row leaves
                        // at once, and a refused send leaves it (`BUS-018`).
                        RowAction::Delete => {
                            let ask = Ask::Delete {
                                document_id: id,
                                name: doc.name.clone(),
                            };
                            if rows.ask(ask).accepted() {
                                rows.docs.update(|v| v.retain(|d| d.document_id != id));
                            }
                        }
                        RowAction::Leave => rows.doubt.set(Some(Doubt::Leave(
                            id,
                            ComposedName::or_placeholder(doc.name.as_ref()),
                        ))),
                    }
                }),
            }
        })
        .collect();
    // The mockup draws the note of the network above the note of the role.
    let network_note = offline.then(|| {
        ambre_chrome::commands::tr!(
            "Offline: a rename, a copy, a delete and a leave wait for the network."
        )
    });
    // Leave stands in for Delete, so only a viewer is told what it cannot do.
    let role_note = match doc.role {
        Role::Owner | Role::Editor => None,
        Role::Viewer | Role::Admin | Role::Member => Some(ambre_chrome::commands::tr!(
            "You can view this document: an editor renames it."
        )),
    };
    let name = ComposedName::or_placeholder(doc.name.as_ref());
    let notes = [network_note, role_note].into_iter().flatten().collect();
    menu_frame(rows, id, kind, name, entries, notes)
}

/// The name of a row as a field, seeded with the name, sent on Enter or on a
/// blur. A name past its budget is refused with the field left open
/// (`SYNC-178`).
pub(super) fn rename_field(rows: Rows, id: Id<Document>) -> impl IntoView {
    let field_ref = NodeRef::<leptos::html::Input>::new();
    let seed = rows.docs.with_untracked(|list| {
        list.iter()
            .find(|d| d.document_id == id)
            .and_then(|d| d.name.as_ref().map(|n| n.as_str().to_owned()))
            .unwrap_or_default()
    });
    Effect::new(move |_| {
        if let Some(field) = field_ref.get() {
            let _ = field.focus();
            field.select();
        }
    });
    let commit = move || {
        let Some(field) = field_ref.get_untracked() else {
            return;
        };
        let Ok(name) = Validated::<ambre_core::Name>::parse(field.value().trim()) else {
            rows.toasts.warning(ambre_core::NAME_TOO_LONG);
            return;
        };
        rows.renaming.set(None);
        if ambre_core::name_is_empty(&name) {
            return;
        }
        let sent = rows.to_logic.with_value(|outbox| {
            outbox.send(LogicCommand::Rest {
                id: ambre_bus::next_request(),
                cmd: RestCommand::RenameDocument {
                    document_id: id,
                    name: name.clone(),
                },
            })
        });
        // Optimistic; the relay re-lists on `DocumentRenamed`. A refused
        // rename keeps the old name (`BUS-018`).
        if sent.accepted() {
            rows.docs.update(|v| {
                if let Some(item) = v.iter_mut().find(|x| x.document_id == id) {
                    item.name = Some(name);
                }
            });
        }
    };
    view! {
        <input
            class="ambre-home-rename-field"
            node_ref=field_ref
            aria-label=ambre_chrome::commands::tr!("Name")
            value=seed
            on:keydown=move |e| match ambre_chrome::typed_key(&e).as_str() {
                "Enter" => commit(),
                "Escape" => rows.renaming.set(None),
                _ => {}
            }
            on:blur=move |_| {
                if rows.renaming.get_untracked() == Some(id) {
                    commit();
                }
            }
        />
    }
}

/// What waits for a confirmation before anything is sent. Each one loses
/// something no undo gives back.
#[derive(Clone)]
pub(super) enum Doubt {
    /// The departure of a member: only an owner invites them back
    /// (`CHROME-540`).
    Leave(Id<Document>, ComposedName),
    /// The final erasure of one document of the trash (`CHROME-041`).
    Erase(Id<Document>, ComposedName),
    /// The final erasure of the whole trash (`CHROME-661`).
    Empty,
}

/// The words of a [`Doubt`]: a heading that names the document between two
/// others, the sentence, and the action.
struct DoubtWords {
    head: (&'static str, Option<ComposedName>, &'static str),
    body: String,
    action: &'static str,
}

impl Doubt {
    fn words(self, trash: &crate::trash::Trash) -> DoubtWords {
        match self {
            Self::Leave(_, name) => DoubtWords {
                head: ("", Some(name), ""),
                body: ambre_chrome::commands::tr!("Only an owner can invite you back.").to_owned(),
                action: ambre_chrome::commands::tr!("Leave document"),
            },
            Self::Erase(_, name) => DoubtWords {
                head: (
                    ambre_chrome::commands::tr!("Delete \""),
                    Some(name),
                    ambre_chrome::commands::tr!("\" for ever?"),
                ),
                body: ambre_chrome::commands::tr!(
                    "The server erases its content, its pictures and its history. Nobody can restore it."
                )
                .to_owned(),
                action: ambre_chrome::commands::tr!("Delete for ever"),
            },
            Self::Empty => DoubtWords {
                head: (ambre_chrome::commands::tr!("Empty the trash?"), None, ""),
                body: crate::trash::empty_words(trash),
                action: ambre_chrome::commands::tr!("Empty the trash"),
            },
        }
    }

    /// Send what the person confirmed.
    fn confirmed(self, rows: Rows) {
        let _ = match self {
            // The Sync worker signs the departure into the membership log,
            // then answers `DocumentLeft`, which drops the row. Nothing is
            // removed before: a refused departure leaves the member in.
            Self::Leave(document_id, _) => rows.to_logic.with_value(|outbox| {
                outbox.send(LogicCommand::Rest {
                    id: ambre_bus::next_request(),
                    cmd: RestCommand::LeaveDocument { document_id },
                })
            }),
            Self::Erase(document_id, _) => rows.ask(Ask::Trash(TrashAct::Erase(document_id))),
            Self::Empty => rows.ask(Ask::Trash(TrashAct::Empty)),
        };
    }
}

/// The confirmation of a [`Doubt`]. A control only sets `rows.doubt`: only the
/// confirming action sends. Cancel, Escape and the backdrop send nothing.
#[component]
pub(super) fn Confirm(rows: Rows) -> impl IntoView {
    let pending = rows.doubt;
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(pending.with(Option::is_some))));
    let close = move || pending.set(None);
    let confirm = move |_| {
        if let Some(doubt) = pending.get_untracked() {
            doubt.confirmed(rows);
        }
        close();
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| close())
            class={ambre_core::StaticKey::<ambre_core::CssClasses>::new("ambre-confirm-dialog")}
        >
            {move || pending.get().map(|doubt| {
                let DoubtWords { head: (before, name, after), body, action } =
                    rows.trash.with_untracked(|t| doubt.words(t));
                view! {
                    <h3>{before}{name.map(ComposedName::into_view)}{after}</h3>
                    <p>{body}</p>
                    <div class="ambre-confirm-actions">
                        <button class="ambre-btn-secondary" on:click=move |_| close()>
                            {ambre_chrome::commands::tr!("Cancel")}
                        </button>
                        <button class="ambre-btn-danger" on:click=confirm>{action}</button>
                    </div>
                }
            })}
        </ambre_chrome::Dialog>
    }
}

/// Formats the relay's last write as a coarse relative time ("2 h ago"). No
/// relay time renders as an empty string rather than a fake date.
///
/// The reader's clock meets the relay's through `Instant::age_at` alone, for
/// display: a reader whose clock runs behind reads "just now".
pub(super) fn rel_time(updated_at: Option<Instant<Relayed>>) -> String {
    let Some(updated_at) = updated_at else {
        return String::new();
    };
    let now = Instant::<UnixMs>::new(js_sys::Date::now() as u64);
    let age_s = updated_at.age_at(now).to_floor::<Sec>().get();
    if age_s < 60 {
        ambre_chrome::commands::tr!("just now").to_owned()
    } else if age_s < 3600 {
        ambre_chrome::commands::trf!("{} min ago", age_s / 60)
    } else if age_s < 86_400 {
        ambre_chrome::commands::trf!("{} h ago", age_s / 3600)
    } else if age_s < 2_592_000 {
        ambre_chrome::commands::trf!("{} d ago", age_s / 86_400)
    } else {
        ambre_chrome::commands::trf!("{} mo ago", age_s / 2_592_000)
    }
}
