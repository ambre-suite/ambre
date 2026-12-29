//! The panels that float over the canvas: the mention list, the mark bar,
//! the emoji picker, the key list and the shortcuts.

use super::MurmureRelay;
use crate::Region;
use crate::message::LogicCommand;
use crate::ui::commands::{KeyPlace, Picking, key_list};
use crate::ui::emoji_form_state::{Ask, Msg, State};
use crate::ui::markers::Cover;
use ambre_bus::{Authored, Instant};
use ambre_chrome::{FormatBar, FormatControl, Pressed};
use ambre_core::Flag as _;
use ambre_core::StaticKey;
use ambre_core::{Css, Point, Px};
use leptos::prelude::*;

/// The three shortcuts that head the channel list (`MURMURE-818`). `Unread` counts the channels
/// of the space shown with unread messages (`MURMURE-819`), and a press narrows the list to them
/// (`MURMURE-820`). `Followed threads` and `Bookmarks` open no view yet (`MURMURE-821`). No press
/// sends anything (`MURMURE-822`). Beside the count of `Unread` stands the control that marks
/// everything read (`MURMURE-1000`), and it leaves with the count.
#[component]
pub fn Shortcuts(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let shown_space = relay.shown_space();
    let count = Memo::new(move |_| {
        let space = shown_space.get();
        relay
            .sidebar
            .with(|s| crate::unread_channels(&s.sections_in(space)))
    });
    let unread = Memo::new(move |_| !count.get().is_zero());
    let mark_tip = crate::ui::commands::COMMANDS
        .iter()
        .find(|c| c.id == crate::ui::commands::MARK_ALL_READ)
        .map(|command| Signal::stored(ambre_chrome::CommandTip::of(command)));
    let waiting = |class: &'static str, words: &'static str| {
        view! {
            <button r#type="button" class=format!("murmure-shortcut {class}") aria-disabled="true">
                <span class="murmure-shortcut-icon" aria-hidden="true"></span>
                <span class="murmure-shortcut-name">{words}</span>
            </button>
        }
    };
    view! {
        <div class="murmure-shortcuts">
            {waiting("murmure-shortcut-threads", ambre_commands::tr!("Followed threads"))}
            <div class="murmure-unread-row">
            <button
                r#type="button"
                class="murmure-shortcut murmure-shortcut-unread"
                aria-pressed=move || relay.narrowing.get().pressed()
                on:click=move |_| relay.narrowing.update(|n| *n = n.toggled())
            >
                <span class="murmure-shortcut-icon" aria-hidden="true"></span>
                <span class="murmure-shortcut-name">{ambre_commands::tr!("Unread")}</span>
                {move || {
                    let count = count.get();
                    (!count.is_zero()).then(|| view! {
                        <span class="murmure-count" aria-label=ambre_commands::tr!("Channels with unread messages")>{count.get()}</span>
                    })
                }}
            </button>
            <Show when=move || unread.get()>
                {mark_tip.map(|tip| view! {
                    <ambre_chrome::IconButton
                        icon=icondata::LuCheckCheck
                        tip=tip
                        look=ambre_chrome::IconLook::Ghost
                        class="murmure-mark-all"
                        on_press=Callback::new(move |()| send.run(LogicCommand::MarkAllRead))
                    />
                })}
            </Show>
            </div>
            {waiting("murmure-shortcut-bookmarks", ambre_commands::tr!("Bookmarks"))}
        </div>
    }
}

/// Say that everything is read, once the relay holds it (`MURMURE-1001`). A
/// refusal shows its own words, and no such line.
pub fn notify_read<S>(
    toasts: ambre_chrome::Toasts,
    ev: &ambre_bus::UiEvent<S, crate::message::Murmure>,
) {
    if matches!(ev, ambre_bus::UiEvent::EverythingRead) {
        toasts.success(ambre_commands::tr!("Everything is marked read.").to_owned());
    }
}

/// The top-left of the canvas a region paints, in the viewport, `(0, 0)`
/// with no such canvas in the page.
fn canvas_origin(region: Region) -> Point<Px<Css>> {
    let id = match region {
        Region::Thread => crate::ui::view::THREAD_CANVAS,
        Region::Channel => crate::ui::view::CHANNEL_CANVAS,
    };
    leptos::web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(id.as_str()))
        .map(|canvas| {
            let rect = canvas.get_bounding_client_rect();
            Point::new(
                Px::<Css>::new(rect.left() as f32),
                Px::<Css>::new(rect.top() as f32),
            )
        })
        .unwrap_or_default()
}

/// The `@` list of a composer, hung above its caret (`MURMURE-555`). The
/// pipe keeps the focus, so the composer takes its keys. A press on an
/// entry picks it and leaves the focus where it was.
#[component]
pub fn MentionPanel(relay: MurmureRelay) -> impl IntoView {
    move || {
        relay.mentions.get().map(|list| {
            let at = list.at.on_page(canvas_origin(list.region));
            let (x, y) = (at.x.get(), at.y.get());
            let entries = list
                .entries
                .iter_enumerated()
                .map(|(index, entry)| {
                    let written = entry.written.clone();
                    let chosen = (index == list.chosen).to_string();
                    let pick = move |ev: leptos::ev::MouseEvent| {
                        ev.prevent_default();
                        relay.pick_mention(index);
                    };
                    // The keyword of the whole channel takes an icon and a
                    // hint of its own, set apart from the members. No member
                    // named `channel` passes for it (`MURMURE-900`).
                    if entry.kind == crate::ui::mention_list::EntryKind::Keyword {
                        view! {
                            <li
                                role="option"
                                class="murmure-mention murmure-mention-keyword"
                                aria-selected=chosen
                                on:mousedown=pick
                            >
                                <span class="murmure-i-megaphone" aria-hidden="true"></span>
                                <span>{written}</span>
                                <span class="murmure-mention-hint">
                                    {ambre_commands::tr!("Notify everyone in the channel")}
                                </span>
                            </li>
                        }
                        .into_any()
                    } else {
                        view! {
                            <li role="option" class="murmure-mention" aria-selected=chosen on:mousedown=pick>
                                {written}
                            </li>
                        }
                        .into_any()
                    }
                })
                .collect_view();
            view! {
                <ul
                    class="murmure-mention-list"
                    role="listbox"
                    aria-label=ambre_commands::tr!("Mention a member")
                    style:left=format!("{x}px")
                    style:top=format!("{y}px")
                >
                    {entries}
                </ul>
            }
        })
    }
}

/// The format bar of a composer, over its selection: the shared bar Prose
/// shows, with the Murmure marks alone (`MURMURE-432`, `CHROME-105`). A
/// press toggles its style and leaves the focus where it was. The bar
/// publishes its reach into `cover` (`CHROME-171`).
#[component]
pub fn MarkBarPanel(
    relay: MurmureRelay,
    cover: RwSignal<ambre_client_core::cover::Cover>,
) -> impl IntoView {
    move || {
        relay.mark_bar.get().map(|bar| {
            let anchor = bar.at.on_page(canvas_origin(bar.region));
            let controls = bar
                .controls
                .into_iter()
                .map(|(style, cover)| {
                    let label = crate::ui::markers::MARK_BAR
                        .iter()
                        .find(|(shown, _)| *shown == style)
                        .map(|(_, label)| ambre_commands::shown(label).to_owned())
                        .unwrap_or_default();
                    let pressed = match cover {
                        Cover::Whole => Pressed::On,
                        Cover::Part => Pressed::Mixed,
                        Cover::None => Pressed::Off,
                    };
                    FormatControl {
                        label,
                        pressed,
                        on_press: Callback::new(move |()| relay.press_mark(style.clone())),
                        icon: None,
                        chord: None,
                        description: None,
                        reach: None,
                    }
                })
                .collect();
            view! { <FormatBar anchor=anchor controls=controls cover=cover /> }
        })
    }
}

/// The emoji picker, open on a composer or on a message (`MURMURE-139`,
/// `MURMURE-140`). The field filters the table by name, and Enter picks the
/// first match. Its emoji come from the table the client holds, so it sends
/// no request (`MURMURE-141`). Escape, the backdrop and Cancel pick nothing.
/// `now` stamps a reaction.
#[component]
pub fn EmojiPicker(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let form = RwSignal::new(State::default());
    let tell = move |msg: Msg| {
        for ask in form.try_update(|form| form.update(msg)).unwrap_or_default() {
            match ask {
                Ask::Pick(emoji) => {
                    if let Some(command) = relay.pick_emoji(emoji, now.run(())) {
                        send.run(command);
                    }
                }
                Ask::Close => relay.picking.set(None),
            }
        }
    };
    Effect::new(move |_| {
        let picking = relay.picking.get();
        tell(Msg::Placed(picking));
        open.set(ambre_chrome::Openness::from_bool(picking.is_some()));
    });
    // The matches build the grid, so a message that keeps them builds nothing.
    let matches = Memo::new(move |_| form.with(State::matches));
    let title = move || match form.with(State::picking) {
        Some(Picking::Reaction(_)) => {
            ambre_commands::tr!("Add a reaction")
        }
        _ => ambre_commands::tr!("Insert an emoji"),
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| tell(Msg::Dismissed))
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-emoji")}
            label=ambre_commands::tr!("Emoji")
        >
            <h2>{title}</h2>
            <input
                r#type="search"
                class="murmure-emoji-search"
                aria-label=ambre_commands::tr!("Search emoji")
                placeholder=ambre_commands::tr!("Search emoji")
                prop:value=move || form.with(|form| form.query().to_owned())
                on:input=move |ev| tell(Msg::Typed(event_target_value(&ev)))
                on:keydown=move |ev| {
                    if ambre_chrome::typed_key(&ev) == "Enter" {
                        ev.prevent_default();
                        tell(Msg::EnterPressed);
                    }
                }
            />
            <div class="murmure-emoji-grid" role="group" aria-label=ambre_commands::tr!("Emoji")>
                {move || {
                    matches
                        .get()
                        .into_iter()
                        .map(|e| {
                            let glyph = e.emoji.as_str().to_owned();
                            view! {
                                <button
                                    r#type="button"
                                    class="murmure-emoji-pick"
                                    aria-label=e.shown_name()
                                    title=e.shown_name()
                                    on:click=move |_| tell(Msg::Picked(e.emoji.clone()))
                                >
                                    {glyph}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            <div class="ambre-dialog-actions">
                <button r#type="button" class="murmure-emoji-cancel" on:click=move |_| tell(Msg::Dismissed)>
                    {ambre_commands::tr!("Cancel")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}

/// The list of the keys Murmure takes, open on the keys command
/// (`MURMURE-540`). Each row names a key, what it does and where. Its keys
/// show at every width (`MURMURE-542`). Escape, the backdrop and Close close
/// it.
#[component]
pub fn KeyList(relay: MurmureRelay) -> impl IntoView {
    let rows = key_list(&ambre_chrome::language());
    view! {
        <ambre_chrome::Dialog
            open=relay.keys
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-keys")}
            label=ambre_commands::shown(&crate::ui::commands::KEYS_TITLE)
        >
            <h2>{ambre_commands::shown(&crate::ui::commands::KEYS_TITLE)}</h2>
            <table class="murmure-keys-table">
                <thead>
                    <tr>
                        <th scope="col">{ambre_commands::tr!("Key")}</th>
                        <th scope="col">{ambre_commands::tr!("Action")}</th>
                        <th scope="col">{ambre_commands::tr!("Where")}</th>
                    </tr>
                </thead>
                <tbody>
                    {rows
                        .clone()
                        .into_iter()
                        .map(|row| {
                            view! {
                                <tr>
                                    // Not the chip of a menu, which hides below
                                    // the desktop width: here the keys are what
                                    // the member asked to read.
                                    <td>
                                        <kbd class="murmure-keys-key">{row.keys.to_string()}</kbd>
                                    </td>
                                    <td>{row.action}</td>
                                    <td>{KeyPlace::words(row.place)}</td>
                                </tr>
                            }
                        })
                        .collect_view()}
                </tbody>
            </table>
            <div class="ambre-dialog-actions">
                <button r#type="button" class="murmure-keys-close" on:click=move |_| relay.keys.set(ambre_chrome::Openness::Closed)>
                    {ambre_commands::tr!("Close")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}
