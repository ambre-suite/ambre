//! The channel header of the command bar with its invite control, and the
//! thread header (`MURMURE-428`).

use super::member_list::{MemberRow, member_view};
use super::{MurmureRelay, spaces};
use crate::MurmurePane;
use crate::message::LogicCommand;
use ambre_bus::ChannelPlace;
use ambre_chrome::Show;
use ambre_core::{Css, Flag as _, Px, Validated};
use leptos::prelude::*;

/// The header of the current channel, in the command bar of the shell
/// (`MURMURE-428`). It reads `#` and the name in bold, then the topic the
/// space lists (`MURMURE-777`, `MURMURE-778`). The controls close it: the
/// call controls the page passes, then the pins (`MURMURE-781`), the members and the search
/// (`MURMURE-782`). Its back control goes to the pane before, and touches
/// nothing but the pane (`MURMURE-168`, `MURMURE-169`). The stylesheet hides
/// it for a channel beside the sidebar. A desktop docks a thread or the members
/// beside the channel, so the header drops it there too (`MURMURE-786`).
#[component]
pub fn ChannelHeader(
    /// The pane the user is in.
    pane: RwSignal<MurmurePane>,
    /// The name, the topic and the search box of the current channel.
    relay: MurmureRelay,
    /// Whether the window is as wide as a desktop, as the stylesheet decides. Narrow when unset.
    #[prop(optional, into)]
    width: Option<Signal<crate::ui::view::WindowWidth>>,
    /// The controls the header holds beside the name: the call controls of the page.
    #[prop(optional)]
    children: Option<Children>,
) -> impl IntoView {
    let width = width.unwrap_or_else(|| Signal::stored(crate::ui::view::WindowWidth::Narrow));
    // The back pops one view. A desktop shows the channel beside a docked thread or member
    // list, so no view stands behind it there (`MURMURE-158`, `MURMURE-786`).
    let backs = move || match pane.get() {
        MurmurePane::ChannelList => false,
        MurmurePane::Channel { .. } => true,
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } | MurmurePane::Pins { .. } => {
            width.get() == crate::ui::view::WindowWidth::Narrow
        }
    };
    let (name, topic) = (relay.channel_name(), relay.channel_topic());
    // A direct message names in the place of a topic the members it waits for (`MURMURE-907`).
    let awaiting = relay.shown_awaiting();
    // One a member named keeps its people in sight there (`MURMURE-992`).
    let people = move || {
        let channel = pane.get().shown_channel()?;
        relay.sidebar.with(|s| {
            s.given_name(channel)?;
            s.people_of(channel).map(Validated::into_string)
        })
    };
    let company = relay.shown_company();
    let shut = relay.shown_shut();
    let has_members = relay.has_members();
    // A space that waits for its first channel names itself in place of the channel
    // (`MURMURE-824`).
    let ready = relay.ready_space();
    // The glyph before the name is the one of its row in the sidebar: `#`, or a lock. A direct
    // message is named by its people, and carries none.
    let kind = Memo::new(move |_| match relay.shown_place() {
        _ if ready.with(Option::is_some) => None,
        Some(ChannelPlace::Direct) => None,
        Some(ChannelPlace::Private(_)) => Some("private"),
        Some(ChannelPlace::Public(_)) => Some("public"),
        None => pane.get().shown_channel().map(|_| "public"),
    });
    let title = move || match ready.get() {
        Some(head) => spaces::head_name(&head),
        None => name.get().map(Validated::into_string).unwrap_or_default(),
    };
    let menu_of = move || {
        let channel = pane.get().shown_channel()?;
        (ready.with(Option::is_none) && relay.has_menu(channel)).then_some(channel)
    };
    let toggle_ref = NodeRef::<leptos::html::Button>::new();
    let open_menu = move |_| {
        let (Some(channel), Some(el)) = (untrack(menu_of), toggle_ref.get_untracked()) else {
            return;
        };
        let under = el.get_bounding_client_rect();
        relay.channel_menu.set(Some(super::ChannelMenuAt {
            channel,
            top: Px::<Css>::new(under.bottom() as f32),
            left: Px::<Css>::new(under.left() as f32),
        }));
    };
    let members_open = move || matches!(pane.get(), MurmurePane::Members { .. });
    let toggle_members = move |()| {
        pane.update(|p| {
            *p = match *p {
                MurmurePane::Members { channel } => MurmurePane::channel(channel),
                other => match other.shown_channel() {
                    Some(channel) => MurmurePane::Members { channel },
                    None => other,
                },
            }
        })
    };
    // The pane names what the header shows, so the stylesheet hides the back
    // control of a channel beside the sidebar.
    let shown = move || match pane.get() {
        MurmurePane::Channel { .. } => "channel",
        MurmurePane::ChannelList => "list",
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } | MurmurePane::Pins { .. } => {
            "panel"
        }
    };
    let search_open = Signal::derive(move || relay.search.with(|s| s.open));
    let search_tip = crate::ui::commands::COMMANDS
        .iter()
        .find(|c| c.id == crate::ui::commands::SEARCH)
        .map(|command| Signal::stored(ambre_chrome::CommandTip::of(command)));
    view! {
        <div class="murmure-channel-header" data-pane=shown>
            <Show when=backs>
                <ambre_chrome::IconButton
                    icon=icondata::LuChevronLeft
                    label=Signal::stored(ambre_commands::tr!("Back").to_owned())
                    look=ambre_chrome::IconLook::Ghost
                    size=ambre_chrome::ControlSize::Large
                    class="murmure-back"
                    on_press=Callback::new(move |()| pane.update(|p| *p = p.back()))
                />
            </Show>
            <h2 class="murmure-channel-title">
                {move || kind.get().map(|kind| view! {
                    <span class="murmure-entry-icon" data-kind=kind aria-hidden="true"></span>
                })}
                <Show
                    when=move || menu_of().is_some()
                    fallback=move || view! { <span class="murmure-channel-name">{title}</span> }
                >
                    <button
                        r#type="button"
                        class="murmure-channel-menu-toggle"
                        aria-haspopup="menu"
                        aria-expanded=move || {
                            ambre_chrome::Openness::from_bool(relay.channel_menu.with(Option::is_some)).aria()
                        }
                        node_ref=toggle_ref
                        on:click=open_menu
                    >
                        <span class="murmure-channel-name">{title}</span>
                        <span class="murmure-i-chevron" aria-hidden="true"></span>
                    </button>
                </Show>
                {move || super::direct::left_mark(company.get())}
            </h2>
            {move || {
                let topic = if ready.with(Option::is_some) {
                    Some(ambre_commands::tr!("Only you, for now").to_owned())
                } else {
                    topic.get().map(Validated::into_string).or_else(|| awaiting.get()).or_else(people)
                };
                topic.map(|topic| view! { <span class="murmure-channel-topic">{topic}</span> })
            }}
            <div
                class="murmure-channel-tools"
                hidden=move || ready.with(Option::is_some) || relay.gone.with(Option::is_some)
            >
                {children.map(|children| children())}
                <span class="murmure-channel-sep" aria-hidden="true"></span>
                <Show when=move || pane.get().shown_channel().is_some()>
                    <PinsToggle relay=relay />
                </Show>
                <Show when=move || has_members.get()>
                    <ambre_chrome::IconButton
                        icon=icondata::LuUsers
                        label=Signal::stored(ambre_commands::tr!("Members").to_owned())
                        look=ambre_chrome::IconLook::Ghost
                        size=ambre_chrome::ControlSize::Large
                        class="murmure-members-toggle"
                        pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(members_open())))
                        on_press=Callback::new(toggle_members)
                    />
                </Show>
                {move || (!shut.get()).then_some(search_tip).flatten().map(|tip| view! {
                    <ambre_chrome::IconButton
                        icon=icondata::LuSearch
                        tip=tip
                        look=ambre_chrome::IconLook::Ghost
                        size=ambre_chrome::ControlSize::Large
                        class="murmure-search-toggle"
                        expanded=Some(search_open)
                        on_press=Callback::new(move |()| relay.toggle_search())
                    />
                })}
            </div>
        </div>
    }
}

/// The pins control of the header, with the count of the pins (`MURMURE-781`).
#[component]
fn PinsToggle(relay: MurmureRelay) -> impl IntoView {
    let pane = relay.pane;
    let count = Memo::new(move |_| {
        let channel = pane.get().shown_channel()?;
        let count = relay.pins.with(|p| p.count(channel));
        (!count.is_zero()).then_some(count.get())
    });
    let open = move || matches!(pane.get(), MurmurePane::Pins { .. });
    let toggle = move |()| {
        pane.update(|p| {
            *p = match *p {
                MurmurePane::Pins { channel } => MurmurePane::channel(channel),
                other => match other.shown_channel() {
                    Some(channel) => MurmurePane::Pins { channel },
                    None => other,
                },
            }
        })
    };
    view! {
        <span class="murmure-pins-control">
            <ambre_chrome::IconButton
                icon=icondata::LuPin
                label=Signal::derive(move || match count.get() {
                    Some(count) => ambre_commands::trf!("Pinned messages, {}", count),
                    None => ambre_commands::tr!("Pinned messages").to_owned(),
                })
                look=ambre_chrome::IconLook::Ghost
                size=ambre_chrome::ControlSize::Large
                class="murmure-pins-toggle"
                pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(open())))
                on_press=Callback::new(toggle)
            />
            <Show when=move || count.get().is_some()>
                <span class="murmure-pins-count" aria-hidden="true">{move || count.get()}</span>
            </Show>
        </span>
    }
}

/// The header of the thread pane, over its canvas (`MURMURE-804`). It reads
/// `Thread` in bold, then a middle dot and `#name` of its channel in a
/// faint ink. A close at its right end goes back to the channel at the
/// root, as Escape in the thread does (`MURMURE-805`, `MURMURE-168`). The stylesheet shows it over
/// the desktop width alone, where the thread docks beside the channel.
#[component]
pub fn ThreadHeader(
    /// The pane the user is in.
    pane: RwSignal<MurmurePane>,
    /// The name of the thread's channel.
    relay: MurmureRelay,
) -> impl IntoView {
    let name = move || {
        let channel = pane.get().shown_channel()?;
        relay.sidebar.with(|s| s.called(channel))
    };
    view! {
        <div class="murmure-thread-header">
            <h2 class="murmure-thread-title">
                {ambre_commands::tr!("Thread")}
                <span class="murmure-thread-channel">
                    {move || {
                        name()
                            .map(|name| format!("\u{b7} {name}"))
                            .unwrap_or_default()
                    }}
                </span>
            </h2>
            <ambre_chrome::IconButton
                icon=icondata::LuX
                label=Signal::stored(ambre_commands::tr!("Close the thread").to_owned())
                look=ambre_chrome::IconLook::Ghost
                size=ambre_chrome::ControlSize::Large
                class="murmure-thread-close"
                on_press=Callback::new(move |()| pane.update(|p| *p = p.back()))
            />
        </div>
    }
}

/// The invite control of a private channel or a direct message (the Murmure
/// channels spec). It opens a list of the members the relay offers, behind
/// a filter that sends nothing. Choosing one fetches their key for the check
/// of the pin, and closes the list.
#[component]
pub fn InviteControl(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let open = relay.invite_open;
    let query = RwSignal::new(String::new());
    let target = relay.invite_target();
    // The sidebar changes with each message, and the channel shown does not.
    let target = Memo::new(move |_| target.get());
    // Another channel closes the list.
    Effect::new(move |_| {
        target.track();
        open.set(ambre_chrome::Openness::Closed);
    });
    let rows = relay.invitees();
    let found = move || {
        rows.with(|members| {
            query.with(|q| {
                crate::find_members(members, q)
                    .into_iter()
                    .cloned()
                    .collect::<Vec<_>>()
            })
        })
    };
    view! {
        <Show when=move || target.get().is_some()>
            <div class="murmure-invite">
                <button
                    r#type="button"
                    class="murmure-invite-toggle"
                    aria-expanded=move || open.get().aria()
                    on:click=move |_| open.update(|o| *o = o.toggled())
                >
                    {ambre_commands::tr!("Invite")}
                </button>
                <Show when=move || open.get() == ambre_chrome::Openness::Open>
                    <div class="murmure-invite-picker">
                        <input
                            class="murmure-invite-filter"
                            type="search"
                            aria-label=ambre_commands::tr!("Find a member to invite")
                            placeholder=ambre_commands::tr!("Find a member")
                            prop:value=move || query.get()
                            on:input=move |ev| query.set(event_target_value(&ev))
                        />
                        <ul aria-label=ambre_commands::tr!("Invite a member")>
                            {move || {
                                found()
                                    .into_iter()
                                    .map(|member| {
                                        let user = member.user_id;
                                        let choose = Callback::new(move |()| {
                                            if let Some(command) = relay.invite(user) {
                                                send.run(command);
                                            }
                                            open.set(ambre_chrome::Openness::Closed);
                                            query.set(String::new());
                                        });
                                        member_view(MemberRow {
                                            choose: Some((choose, ambre_commands::tr!("Invite"))),
                                            ..MemberRow::of(member)
                                        })
                                    })
                                    .collect_view()
                            }}
                        </ul>
                    </div>
                </Show>
            </div>
        </Show>
    }
}
