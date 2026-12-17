//! The panels that float over the canvas: the mention list, the mark bar,
//! the emoji picker, the key list and the shortcuts.

use super::MurmureRelay;
use crate::Region;
use crate::message::LogicCommand;
use crate::ui::commands::{KeyPlace, Picking, key_list};
use crate::ui::emoji;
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
/// sends anything (`MURMURE-822`).
#[component]
pub fn Shortcuts(relay: MurmureRelay) -> impl IntoView {
    let shown_space = relay.shown_space();
    let count = Memo::new(move |_| {
        let space = shown_space.get();
        relay
            .sidebar
            .with(|s| crate::unread_channels(&s.sections_in(space)))
    });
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
            {waiting("murmure-shortcut-threads", ambre_commands::tr!("Followed threads", "Fils suivis"))}
            <button
                r#type="button"
                class="murmure-shortcut murmure-shortcut-unread"
                aria-pressed=move || relay.narrowing.get().pressed()
                on:click=move |_| relay.narrowing.update(|n| *n = n.toggled())
            >
                <span class="murmure-shortcut-icon" aria-hidden="true"></span>
                <span class="murmure-shortcut-name">{ambre_commands::tr!("Unread", "Non lus")}</span>
                {move || {
                    let count = count.get();
                    (!count.is_zero()).then(|| view! {
                        <span class="murmure-count" aria-label=ambre_commands::tr!("Channels with unread messages", "Canaux avec des messages non lus")>{count.get()}</span>
                    })
                }}
            </button>
            {waiting("murmure-shortcut-bookmarks", ambre_commands::tr!("Bookmarks", "Signets"))}
        </div>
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
                                    {ambre_commands::tr!("Notify everyone in the channel", "Notifier tout le canal")}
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
                    aria-label=ambre_commands::tr!("Mention a member", "Mentionner un membre")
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
    let query = RwSignal::new(String::new());
    Effect::new(move |_| {
        let picking = relay.picking.with(Option::is_some);
        if picking {
            query.set(String::new());
        }
        open.set(ambre_chrome::Openness::from_bool(picking));
    });
    let pick = move |emoji: &ambre_bus::Emoji| {
        if let Some(command) = relay.pick_emoji(emoji.clone(), now.run(())) {
            send.run(command);
        }
    };
    let title = move || match relay.picking.get() {
        Some(Picking::Reaction(_)) => {
            ambre_commands::tr!("Add a reaction", "Ajouter une r\u{e9}action")
        }
        _ => ambre_commands::tr!("Insert an emoji", "Ins\u{e9}rer un emoji"),
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| relay.picking.set(None))
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-emoji")}
            label=ambre_commands::tr!("Emoji", "Emoji")
        >
            <h2>{title}</h2>
            <input
                r#type="search"
                class="murmure-emoji-search"
                aria-label=ambre_commands::tr!("Search emoji", "Rechercher un emoji")
                placeholder=ambre_commands::tr!("Search emoji", "Rechercher un emoji")
                prop:value=move || query.get()
                on:input=move |ev| query.set(event_target_value(&ev))
                on:keydown=move |ev| {
                    if ev.key() == "Enter" {
                        ev.prevent_default();
                        if let Some(first) = emoji::search(&query.get_untracked()).first() {
                            pick(&first.emoji);
                        }
                    }
                }
            />
            <div class="murmure-emoji-grid" role="group" aria-label="Emoji">
                {move || {
                    emoji::search(&query.get())
                        .into_iter()
                        .map(|e| {
                            let glyph = e.emoji.as_str().to_owned();
                            view! {
                                <button
                                    r#type="button"
                                    class="murmure-emoji-pick"
                                    aria-label=e.name
                                    title=e.name
                                    on:click=move |_| pick(&e.emoji)
                                >
                                    {glyph}
                                </button>
                            }
                        })
                        .collect_view()
                }}
            </div>
            <div class="ambre-dialog-actions">
                <button class="murmure-emoji-cancel" on:click=move |_| relay.picking.set(None)>
                    {ambre_commands::tr!("Cancel", "Annuler")}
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
                        <th scope="col">{ambre_commands::tr!("Key", "Cl\u{e9}")}</th>
                        <th scope="col">{ambre_commands::tr!("Action", "Action")}</th>
                        <th scope="col">{ambre_commands::tr!("Where", "O\u{f9}")}</th>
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
                <button class="murmure-keys-close" on:click=move |_| relay.keys.set(ambre_chrome::Openness::Closed)>
                    {ambre_commands::tr!("Close", "Fermer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}
