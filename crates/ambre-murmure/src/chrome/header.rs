//! The channel header of the command bar, the thread header, and the member
//! list of the panel (`MURMURE-428`).

use super::{MurmureRelay, spaces};
use crate::MurmurePane;
use crate::message::LogicCommand;
use crate::message::{MemberView, Presence};
use ambre_chrome::PaletteKey;
use ambre_chrome::Show;
use ambre_core::Validated;
use leptos::prelude::*;

/// The header of the current channel, in the command bar of the shell
/// (`MURMURE-428`). It reads `#` and the name in bold, then the topic the
/// space lists (`MURMURE-777`, `MURMURE-778`). The controls close it: the
/// call controls the page passes, then the members and the search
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
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } => {
            width.get() == crate::ui::view::WindowWidth::Narrow
        }
    };
    let (name, topic) = (relay.channel_name(), relay.channel_topic());
    // A direct message names in the place of a topic the members it waits for (`MURMURE-907`).
    let awaiting = relay.shown_awaiting();
    let (has_members, hashed) = (relay.has_members(), relay.shows_space_channel());
    // A space that waits for its first channel names itself in place of the channel
    // (`MURMURE-824`).
    let ready = relay.ready_space();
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
        MurmurePane::Thread { .. } | MurmurePane::Members { .. } => "panel",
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
                    label=Signal::stored(ambre_commands::tr!("Back", "Retour").to_owned())
                    look=ambre_chrome::IconLook::Ghost
                    size=ambre_chrome::ControlSize::Large
                    class="murmure-back"
                    on_press=Callback::new(move |()| pane.update(|p| *p = p.back()))
                />
            </Show>
            <h2 class="murmure-channel-title">
                <Show when=move || hashed.get() && ready.with(Option::is_none)>
                    <span class="murmure-channel-hash" aria-hidden="true">"#"</span>
                </Show>
                <span class="murmure-channel-name">{move || match ready.get() {
                    Some(head) => spaces::head_name(&head),
                    None => name.get().map(Validated::into_string).unwrap_or_default(),
                }}</span>
            </h2>
            {move || {
                let topic = if ready.with(Option::is_some) {
                    Some(ambre_commands::tr!("Only you, for now", "Vous seul, pour l'instant").to_owned())
                } else {
                    topic.get().map(Validated::into_string).or_else(|| awaiting.get())
                };
                topic.map(|topic| view! { <span class="murmure-channel-topic">{topic}</span> })
            }}
            <div class="murmure-channel-tools" hidden=move || ready.with(Option::is_some)>
                {children.map(|children| children())}
                <span class="murmure-channel-sep" aria-hidden="true"></span>
                <Show when=move || has_members.get()>
                    <ambre_chrome::IconButton
                        icon=icondata::LuUsers
                        label=Signal::stored(ambre_commands::tr!("Members", "Membres").to_owned())
                        look=ambre_chrome::IconLook::Ghost
                        size=ambre_chrome::ControlSize::Large
                        class="murmure-members-toggle"
                        pressed=Some(Signal::derive(move || ambre_chrome::Pressed::from_bool(members_open())))
                        on_press=Callback::new(toggle_members)
                    />
                </Show>
                {search_tip.map(|tip| view! {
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
    let name = relay.channel_name();
    view! {
        <div class="murmure-thread-header">
            <h2 class="murmure-thread-title">
                {ambre_commands::tr!("Thread", "Fil")}
                <span class="murmure-thread-channel">
                    {move || {
                        name.get()
                            .map(|name| format!("\u{b7} #{}", name.as_str()))
                            .unwrap_or_default()
                    }}
                </span>
            </h2>
            <ambre_chrome::IconButton
                icon=icondata::LuX
                label=Signal::stored(ambre_commands::tr!("Close the thread", "Fermer le fil").to_owned())
                look=ambre_chrome::IconLook::Ghost
                size=ambre_chrome::ControlSize::Large
                class="murmure-thread-close"
                on_press=Callback::new(move |()| pane.update(|p| *p = p.back()))
            />
        </div>
    }
}

/// The member list of the space the current channel lies in (the Murmure
/// members spec). Each row shows the avatar, the display name and the
/// presence mark of one member (`MURMURE-441`, `MURMURE-442`). A member who
/// watches the current channel takes the mark of it (`MURMURE-519`). The filter
/// runs on what the page holds, and sends nothing (`MURMURE-454`). Choosing
/// another member goes through the relay, as in the palette (`MURMURE-455`),
/// and `send` carries what it answers.
#[component]
pub fn MemberList(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let rows = relay.shown_members();
    let watchers = relay.shown_watchers();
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
        <div class="murmure-members">
            <input
                class="murmure-members-filter"
                type="search"
                aria-label=ambre_commands::tr!("Find a member", "Trouver un membre")
                placeholder=ambre_commands::tr!("Find a member", "Trouver un membre")
                prop:value=move || query.get()
                on:input=move |ev| query.set(event_target_value(&ev))
            />
            <ul aria-label=ambre_commands::tr!("Members", "Membres")>
                {move || {
                    let me = relay.me.get();
                    let here = watchers.get();
                    found()
                        .into_iter()
                        .map(|member| {
                            let user = member.user_id;
                            let watching = if here.contains(&user) {
                                Watching::Here
                            } else {
                                Watching::Elsewhere
                            };
                            let choose = (Some(user) != me)
                                .then(|| {
                                    Callback::new(move |()| {
                                        if let Some(command) = relay.choose(PaletteKey::Member(user)) {
                                            send.run(command);
                                        }
                                    })
                                });
                            member_view(member, watching, choose.map(|choose| (choose, ambre_commands::tr!("Message", "\u{c9}crire"))))
                        })
                        .collect_view()
                }}
            </ul>
        </div>
    }
}

/// The invite control of a private channel or a direct message (the Murmure
/// channels spec). It opens a list of the members the relay offers, behind
/// a filter that sends nothing. Choosing one fetches their key for the check
/// of the pin, and closes the list.
#[component]
pub fn InviteControl(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    let query = RwSignal::new(String::new());
    let target = relay.invite_target();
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
                    class="murmure-invite-toggle"
                    aria-expanded=move || open.get().aria()
                    on:click=move |_| open.update(|o| *o = o.toggled())
                >
                    {ambre_commands::tr!("Invite", "Inviter")}
                </button>
                <Show when=move || open.get() == ambre_chrome::Openness::Open>
                    <div class="murmure-invite-picker">
                        <input
                            class="murmure-invite-filter"
                            type="search"
                            aria-label=ambre_commands::tr!("Find a member to invite", "Trouver un membre \u{e0} inviter")
                            placeholder=ambre_commands::tr!("Find a member", "Trouver un membre")
                            prop:value=move || query.get()
                            on:input=move |ev| query.set(event_target_value(&ev))
                        />
                        <ul aria-label=ambre_commands::tr!("Invite a member", "Inviter un membre")>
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
                                        member_view(member, Watching::Elsewhere, Some((choose, ambre_commands::tr!("Invite", "Inviter"))))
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

/// Whether a member watches the channel the pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Watching {
    Elsewhere,
    Here,
}

/// One member: the avatar, the name, then the presence mark. The marks
/// differ in shape as well as in colour, and each carries its word for a
/// screen reader (`MURMURE-443`, `MURMURE-520`). A member [`Watching::Here`]
/// watches the current channel. A row the user may act on is a button, titled by the verb
/// of what it does; the user's own row is not.
fn member_view(
    member: MemberView,
    watching: Watching,
    choose: Option<(Callback<()>, &'static str)>,
) -> impl IntoView {
    let (state, word) = match member.presence {
        _ if watching == Watching::Here => ("here", "In this channel"),
        Presence::Online => ("online", ambre_commands::tr!("Online", "En ligne")),
        Presence::Offline => ("offline", ambre_commands::tr!("Offline", "Hors ligne")),
    };
    let color = ambre_draw::peer_rgb(&member.user_id);
    let display_name = member.display_name;
    let name = display_name.as_str().to_owned();
    let who = view! {
        <ambre_chrome::Avatar name=display_name color=color user=Some(member.user_id) />
        <span class="murmure-member-name">{name.clone()}</span>
        <span class="murmure-presence" data-presence=state role="img" aria-label=word></span>
    };
    view! {
        <li class="murmure-member">
            {match choose {
                Some((choose, verb)) => {
                    view! {
                        <button
                            r#type="button"
                            class="murmure-member-open"
                            title=format!("{verb} {name}")
                            on:click=move |_| choose.run(())
                        >
                            {who}
                        </button>
                    }
                        .into_any()
                }
                None => who.into_any(),
            }}
        </li>
    }
}
