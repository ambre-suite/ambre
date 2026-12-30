//! The version history of a document (`ambre-spec-versions.md section 5`). It
//! holds the list in place of the context panel, the header of an open version
//! and the question before a restore.
//!
//! It draws `version_history_form_state::State` and tells it what the user
//! did. Each decision lives there, tested with no browser.

use ambre_bus::{MemberInfo, VersionFailure};
use ambre_chrome::commands::{tr, trf, words};
use ambre_chrome::{ConfirmDialog, For, IconButton, IconLook, PanelPrefs, Show, Writing};
use ambre_core::id::{self, Id};
use ambre_core::{
    CssClasses, DisplayName, DocVersion, DocVersionKind, Flag as _, StaticKey, Validated,
};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos_icons::Icon;

use crate::version_history_form_state::{Kept, Msg, Naming, Stage, State};

/// What each part of the history reads and tells.
#[derive(Clone, Copy)]
pub(crate) struct History {
    pub(crate) state: RwSignal<State>,
    pub(crate) tell: Callback<Msg>,
    /// Whether the user may write the document. The page of an open version
    /// reads only, whoever opens it.
    pub(crate) role: Signal<Writing>,
    /// The members, whose names of today the rows show.
    pub(crate) members: RwSignal<Vec<MemberInfo>>,
}

impl History {
    fn read<T>(self, read: impl FnOnce(&State) -> T) -> T {
        self.state.with(read)
    }

    fn writes(self) -> bool {
        self.role.get() == Writing::Allowed
    }

    /// The name of who marked `version`: the one the member shows today, or
    /// the one the version kept.
    fn author(self, version: &DocVersion) -> Option<Validated<DisplayName>> {
        let known = self.members.with(|members| {
            let by = version.by?;
            let member = members.iter().find(|m| m.user_id == by)?;
            Some(member.display_name.clone())
        });
        known.or_else(|| version.author.clone())
    }
}

/// The words a version is listed under.
fn label(version: &DocVersion) -> String {
    match (&version.name, version.kind) {
        (Some(name), _) => name.as_str().to_owned(),
        (None, DocVersionKind::BeforeRestore) => tr!("Before the restore").to_owned(),
        (None, DocVersionKind::Automatic | DocVersionKind::Saved) => {
            tr!("Automatic version").to_owned()
        }
    }
}

/// Why a version did not open.
fn failure(cause: VersionFailure) -> &'static str {
    match cause {
        VersionFailure::NotFetched => tr!("Connect once to open old versions."),
        VersionFailure::Stopped => tr!(
            "This device could not open this version: it lacks the memory. The document is not changed."
        ),
        VersionFailure::Unreadable | VersionFailure::Refused => {
            tr!("This version could not be opened. The document is not changed.")
        }
    }
}

/// Gives the focus to the first element of `root` that `selector` finds, once
/// the page has drawn it.
fn focus_in(root: NodeRef<leptos::html::Aside>, selector: String) {
    request_animation_frame(move || {
        let found = root
            .try_get_untracked()
            .flatten()
            .and_then(|root| root.query_selector(&selector).ok().flatten())
            .and_then(|found| found.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(found) = found {
            let _ = found.focus();
        }
    });
}

/// One line of the list.
#[derive(Clone, PartialEq)]
enum Line {
    Day(String),
    Version(DocVersion),
}

/// The versions with the title of each day over its first one.
fn lines(versions: Vec<DocVersion>) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut last = None;
    for version in versions {
        let day = ambre_chrome::day_title(version.at);
        if last.as_ref() != Some(&day) {
            lines.push(Line::Day(day.clone()));
            last = Some(day);
        }
        lines.push(Line::Version(version));
    }
    lines
}

/// The list of the versions, in place of the context panel and on its side.
/// A phone shows it as a sheet, which gives way to the version chosen.
#[component]
pub(crate) fn VersionPanel(history: History, prefs: PanelPrefs) -> impl IntoView {
    let History { tell, .. } = history;
    let root = NodeRef::<leptos::html::Aside>::new();
    let close = Callback::new(move |()| tell.run(Msg::Closed));
    // A command that shows its result in the context panel takes the place
    // back, and so does the chord that folds it.
    ambre_chrome::on_panel_asked(close);
    // The list says who marked a version, so it opens on its first button.
    Effect::new(move |_| {
        if root.get().is_some() {
            focus_in(root, "button:not(.ambre-version-close)".to_owned());
        }
    });
    let end_naming = Callback::new(move |msg: Msg| {
        let row = match history.state.with_untracked(State::naming) {
            Some(Naming::Of(version)) => format!("[data-version=\"{version}\"] button"),
            Some(Naming::New) | None => ".ambre-version-save".to_owned(),
        };
        tell.run(msg);
        if history.state.with_untracked(|s| s.naming().is_none()) {
            focus_in(root, row);
        }
    });
    let form = move |naming: Naming| {
        let shown = Memo::new(move |_| history.read(State::naming) == Some(naming));
        view! {
            <Show when=move || shown.get()>
                <NameForm history=history on_end=end_naming />
            </Show>
        }
    };
    let listed = Memo::new(move |_| history.read(State::listed));
    let chosen = Memo::new(move |_| history.read(State::marked));
    let sheet = move || {
        if history.read(|s| s.view().is_some()) {
            "closed"
        } else {
            "document"
        }
    };
    view! {
        <div
            class="ambre-sheet-scrim"
            data-open=move || if sheet() == "document" { "true" } else { "false" }
            aria-hidden="true"
            on:click=move |_| close.run(())
        ></div>
        <aside
            class="ambre-ctx-panel ambre-versions"
            node_ref=root
            aria-label=tr!("Version history")
            data-side=move || prefs.side.get().as_str()
            data-fold="open"
            data-sheet=sheet
            style:--ctx-panel-w=move || format!("{}px", prefs.width.get().get().get())
        >
            <div class="ambre-ctx-body">
                <header class="ambre-ctx-head">
                    <div class="ambre-ctx-heading">
                        <h2 class="ambre-ctx-title">{tr!("Version history")}</h2>
                    </div>
                    <IconButton
                        look=IconLook::Ghost
                        icon=icondata::LuX
                        label=tr!("Close the version history")
                        on_press={close}
                        {..}
                        class:ambre-version-close=true
                    />
                </header>
                <div class="ambre-versions-list">
                    <Show when=move || history.writes()>
                        <Show when=move || history.read(State::naming) != Some(Naming::New)>
                            <button
                                r#type="button"
                                class="ambre-btn-secondary ambre-version-save"
                                on:click=move |_| tell.run(Msg::NamePressed(Naming::New))
                            >
                                <Icon icon=icondata::LuPlus />
                                {tr!("Save this version")}
                            </button>
                        </Show>
                        {form(Naming::New)}
                    </Show>
                    <label class="ambre-version-named">
                        <input
                            type="checkbox"
                            prop:checked=move || history.read(State::named_only) == Kept::Named
                            on:change=move |ev| {
                                let on = event_target_checked(&ev);
                                tell.run(Msg::NamedOnly(Kept::from_bool(on)));
                            }
                        />
                        {tr!("Named versions only")}
                    </label>
                    {move || history.read(State::trouble).map(|cause| view! {
                        <p class="ambre-version-trouble" role="alert">{failure(cause)}</p>
                    })}
                    <div class="ambre-version" class:is-chosen=move || chosen.get().is_none()>
                        <button
                            r#type="button"
                            class="ambre-version-open ambre-version-now"
                            aria-current=move || if chosen.get().is_none() { "true" } else { "false" }
                            on:click=move |_| tell.run(Msg::BackPressed)
                        >
                            <span class="ambre-avatar ambre-version-mark" aria-hidden="true">
                                <Icon icon=icondata::LuHistory />
                            </span>
                            <b>{tr!("Current version")}</b>
                            <small>{tr!("Now")}</small>
                        </button>
                    </div>
                    <For
                        each=move || listed.get().map(lines).unwrap_or_default()
                        key=|line| match line {
                            Line::Day(day) => day.clone(),
                            Line::Version(v) => format!("{}{:?}{:?}", v.id, v.name, v.author),
                        }
                        children=move |line| match line {
                            Line::Day(day) => view! { <h3 class="ambre-version-day">{day}</h3> }.into_any(),
                            Line::Version(version) => {
                                let id = version.id;
                                view! {
                                    <Show when=move || history.read(State::naming) != Some(Naming::Of(id))>
                                        <VersionRow history=history version=version.clone() chosen=chosen />
                                    </Show>
                                    {form(Naming::Of(id))}
                                }
                                .into_any()
                            }
                        }
                    />
                    {move || listed.with(|listed| listed.as_ref().is_some_and(Vec::is_empty)).then(|| view! {
                        <p class="ambre-version-none">{none(history.read(State::named_only))}</p>
                    })}
                </div>
            </div>
        </aside>
    }
}

/// What an empty list says.
fn none(named_only: Kept) -> &'static str {
    match named_only {
        Kept::Named => tr!("No named version yet."),
        Kept::All => tr!("No version yet. Ambre saves one as you work."),
    }
}

/// One version of the list: who marked it and when, then its menu.
#[component]
fn VersionRow(
    history: History,
    version: DocVersion,
    chosen: Memo<Option<Id<id::DocVersion>>>,
) -> impl IntoView {
    let History { tell, .. } = history;
    let id = version.id;
    let words = label(&version);
    let hour = ambre_chrome::hour_of(version.at);
    let named = version.name.is_some();
    let by = version.by;
    let author = {
        let version = version.clone();
        Memo::new(move |_| history.author(&version))
    };
    let is_chosen = Memo::new(move |_| chosen.get() == Some(id));
    let waits = move || {
        history.read(|s| matches!(s.stage(), Stage::Opening { version, .. } if version == id))
    };
    let item = move |class: &'static str, icon: icondata::Icon, text: &'static str, msg: Msg| {
        view! {
            <button
                r#type="button"
                role="menuitem"
                class=format!("ambre-menu-item {class}")
                on:click=move |_| tell.run(msg.clone())
            >
                <Icon icon=icon />
                <span>{text}</span>
            </button>
        }
    };
    view! {
        <div class="ambre-version" class:is-chosen=move || is_chosen.get() data-version=id.to_string()>
            <button
                r#type="button"
                class="ambre-version-open"
                aria-current=move || if is_chosen.get() { "true" } else { "false" }
                aria-busy=move || if waits() { "true" } else { "false" }
                on:click=move |_| tell.run(Msg::Picked(id))
            >
                <span
                    class="ambre-avatar"
                    aria-hidden="true"
                    style:background=by.map(|user| ambre_draw::peer_rgb(&user).to_string())
                    style:color=by.map(|user| ambre_draw::peer_rgb(&user).initials_ink().to_string())
                >
                    {ambre_chrome::avatar_face(Signal::stored(by), move || {
                        author.with(|name| ambre_chrome::avatar_initials(name.as_ref().map_or("", Validated::as_str)))
                    })}
                </span>
                <b class:is-unnamed=!named>{words.clone()}</b>
                <small>
                    {move || match author.get() {
                        _ if waits() => tr!("Opening...").to_owned(),
                        Some(name) => trf!("{time}, {author}", time = hour, author = name.as_str()),
                        None => hour.clone(),
                    }}
                </small>
            </button>
            <ambre_chrome::HeaderMenu
                label=trf!("Actions on {version}", version = words)
                class={StaticKey::<CssClasses>::new("ambre-version-menu")}
                trigger=move || view! { <Icon icon=icondata::LuEllipsis /> }
            >
                {history.writes().then(|| item(
                    "ambre-version-rename",
                    icondata::LuPencilLine,
                    if named { tr!("Rename") } else { tr!("Name this version") },
                    Msg::NamePressed(Naming::Of(id)),
                ))}
                {item("ambre-version-copy", icondata::LuCopy, tr!("Make a copy"), Msg::CopyOf(id))}
                {(named && history.writes()).then(|| item(
                    "ambre-version-delete",
                    icondata::LuTrash2,
                    tr!("Delete the version"),
                    Msg::DeletePressed(id),
                ))}
            </ambre_chrome::HeaderMenu>
        </div>
    }
}

/// The form that names a version. It takes the focus as it shows, and gives
/// it back through `on_end`.
#[component]
fn NameForm(history: History, on_end: Callback<Msg>) -> impl IntoView {
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if let Some(input) = field.get() {
            let _ = input.focus();
            input.select();
        }
    });
    view! {
        <form
            class="ambre-version-form"
            on:submit=move |ev: leptos::ev::SubmitEvent| {
                ev.prevent_default();
                on_end.run(Msg::Named);
            }
            on:keydown=move |ev| {
                if ambre_chrome::typed_key(&ev) == "Escape" {
                    ev.stop_propagation();
                    on_end.run(Msg::NameCancelled);
                }
            }
        >
            <label>
                {tr!("Name of the version")}
                <input
                    node_ref=field
                    type="text"
                    autocomplete="off"
                    maxlength=ambre_core::DOC_VERSION_NAME_MAX_CHARS
                    placeholder=tr!("Sent to the customer")
                    prop:value=history.state.with_untracked(|s| s.typed().to_owned())
                    on:input=move |ev| history.tell.run(Msg::Typed(event_target_value(&ev)))
                />
            </label>
            <div class="ambre-confirm-actions">
                <button r#type="button" class="ambre-btn-secondary" on:click=move |_| on_end.run(Msg::NameCancelled)>
                    {tr!("Cancel")}
                </button>
                <button
                    r#type="submit"
                    class="ambre-btn-primary"
                    disabled=move || history.read(|s| s.name().is_none())
                >
                    {tr!("Save")}
                </button>
            </div>
        </form>
    }
}

/// The two actions of an open version. A reader copies it alone.
fn version_actions(history: History) -> impl IntoView {
    let History { tell, .. } = history;
    let idle = move || !history.read(|s| matches!(s.stage(), Stage::Version(..)));
    view! {
        <button
            r#type="button"
            class="ambre-btn-secondary ambre-version-copy-open"
            disabled=idle
            on:click=move |_| tell.run(Msg::CopyPressed)
        >
            {tr!("Make a copy")}
        </button>
        <Show when=move || history.writes()>
            <button
                r#type="button"
                class="ambre-btn-primary ambre-version-restore"
                aria-haspopup="dialog"
                disabled=idle
                on:click=move |_| tell.run(Msg::RestorePressed)
            >
                {tr!("Restore this version")}
            </button>
        </Show>
    }
}

/// The header of an open version, in place of the header of the document.
#[component]
pub(crate) fn VersionHeader(history: History) -> impl IntoView {
    let shown = Memo::new(move |_| history.read(State::shown));
    let detail = move || {
        let version = shown.get()?;
        let day = ambre_chrome::day_title(version.at);
        let hour = ambre_chrome::hour_of(version.at);
        Some(match history.author(&version) {
            Some(name) => trf!(
                "{day}, {time}, {author}. Read only.",
                day = day,
                time = hour,
                author = name.as_str()
            ),
            None => trf!("{day}, {time}. Read only.", day = day, time = hour),
        })
    };
    view! {
        <div class="ambre-version-header">
            <IconButton
                look=IconLook::Ghost
                icon=icondata::LuArrowLeft
                label=tr!("Back to the document")
                on_press=Callback::new(move |()| history.tell.run(Msg::BackPressed))
                {..}
                class:ambre-version-back=true
            />
            <b>{move || shown.with(|v| v.as_ref().map(label))}</b>
            <small role="status">{detail}</small>
            <div class="ambre-version-actions">{version_actions(history)}</div>
        </div>
    }
}

/// The question before a restore, which every member sees the effect of.
#[component]
pub(crate) fn RestoreDialog(history: History) -> impl IntoView {
    let History { tell, .. } = history;
    let title = Signal::derive(move || {
        let version = history.read(State::shown);
        version.map_or_else(String::new, |version| match &version.name {
            Some(name) => trf!("Restore \"{name}\"?", name = name.as_str()),
            None => trf!(
                "Restore the version of {time}?",
                time = ambre_chrome::hour_of(version.at)
            ),
        })
    });
    view! {
        <ConfirmDialog
            asked=Signal::derive(move || history.read(State::asks_restore))
            title=title
            on_cancel=Callback::new(move |()| tell.run(Msg::RestoreCancelled))
        >
            <p>
                {tr!("The document goes back to it for everyone. What it shows now stays in the list, so you can come back. Comments stay, except on a paragraph deleted long ago: it comes back without them.")}
            </p>
            <div class="ambre-confirm-actions">
                <button r#type="button" class="ambre-btn-secondary" on:click=move |_| tell.run(Msg::RestoreCancelled)>
                    {tr!("Cancel")}
                </button>
                <button r#type="button" class="ambre-btn-primary ambre-version-confirm" on:click=move |_| tell.run(Msg::RestoreConfirmed)>
                    {tr!("Restore")}
                </button>
            </div>
        </ConfirmDialog>
    }
}

/// The entry of the Ambre menu that opens the list (`CHROME-379`).
pub(super) fn menu_entry(on_open: Callback<()>) -> impl IntoView {
    view! {
        <button
            r#type="button"
            role="menuitem"
            class="ambre-menu-item ambre-menu-history"
            on:click=move |_| on_open.run(())
        >
            <Icon icon=icondata::LuHistory />
            <span>{words!("Version history").pick(&ambre_chrome::language()).into_string()}</span>
        </button>
    }
}
