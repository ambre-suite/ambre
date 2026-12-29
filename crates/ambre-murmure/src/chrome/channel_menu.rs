//! The menu of a channel, under its name in the header and on its row of the
//! sidebar. The page that says an owner deleted what it showed is here too.

use super::MurmureRelay;
use crate::MurmurePane;
use crate::message::LogicCommand;
use crate::ui::channel_menu::{ChannelAct, Gone, Parting};
use ambre_bus::ChannelPlace;
use ambre_chrome::Show;
use ambre_client_core::{ChannelVisibility, Muting, NotifyLevel, SettingChange};
use ambre_core::id::{Channel, Id};
use ambre_core::{Css, Px, Validated, Visibility};
use leptos::prelude::*;

/// Where the menu of a channel hangs, in the coordinates of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMenuAt {
    pub channel: Id<Channel>,
    pub top: Px<Css>,
    pub left: Px<Css>,
}

impl MurmureRelay {
    /// The rows of the menu of `channel`, none for one the user is no member
    /// of.
    fn channel_acts(&self, channel: Id<Channel>) -> Vec<ChannelAct> {
        let Some(place) = self.sidebar.with(|s| s.place_of(channel)) else {
            return Vec::new();
        };
        ChannelAct::offered(place, self.space_role(place), self.own_role(channel))
    }

    /// Whether `channel` has a menu.
    pub(super) fn has_menu(&self, channel: Id<Channel>) -> bool {
        self.sidebar.with(|s| s.place_of(channel)).is_some()
    }

    /// Ask the shell to leave `channel`. The engine lists the members of an
    /// open channel alone, so a private one opens first.
    pub(super) fn ask_to_leave(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        let (space, visibility) = match self.sidebar.with_untracked(|s| s.place_of(channel))? {
            ChannelPlace::Public(space) => (space, Visibility::Public),
            ChannelPlace::Private(space) => (space, Visibility::Private),
            ChannelPlace::Direct => {
                let open = self.select(channel);
                self.parting.set(Some(Parting::LeaveDirect {
                    channel,
                    name: self.words_of(channel),
                }));
                return open;
            }
        };
        let open = match visibility {
            Visibility::Private => self.select(channel),
            Visibility::Public => None,
        };
        self.parting.set(Some(Parting::LeaveChannel {
            channel,
            space,
            visibility,
            name: self.words_of(channel),
        }));
        open
    }

    fn ask_to_delete(&self, channel: Id<Channel>) {
        let place = self.sidebar.with_untracked(|s| s.place_of(channel));
        if let Some(space) = place.and_then(ChannelPlace::space) {
            self.parting.set(Some(Parting::DeleteChannel {
                channel,
                space,
                name: self.words_of(channel),
            }));
        }
    }

    /// The name of `channel` in a sentence: a public one carries its hash.
    pub(super) fn words_of(&self, channel: Id<Channel>) -> String {
        let name = self.name_of(channel).map(Validated::into_string);
        let public = self
            .sidebar
            .with_untracked(|s| matches!(s.place_of(channel), Some(ChannelPlace::Public(_))));
        match name {
            Some(name) if public => format!("#{name}"),
            Some(name) => name,
            None => ambre_commands::tr!("this channel").to_owned(),
        }
    }

    /// Keep what the page says once `channel` leaves it for the trash, when
    /// the page shows it. An owner finds it in their own trash.
    pub(super) fn note_trashed_channel(&self, channel: Id<Channel>) {
        if self.pane.get_untracked().shown_channel() != Some(channel)
            || untrack(|| self.channel_acts(channel)).contains(&ChannelAct::Delete)
        {
            return;
        }
        let (space, visibility) = match self.sidebar.with_untracked(|s| s.place_of(channel)) {
            Some(ChannelPlace::Public(space)) => (space, Visibility::Public),
            Some(ChannelPlace::Private(space)) => (space, Visibility::Private),
            Some(ChannelPlace::Direct) | None => return,
        };
        self.gone.set(Some(Gone::Channel {
            name: self.words_of(channel),
            space: untrack(|| self.space_name(space)),
            visibility,
        }));
    }

    /// The same for `space`, when the page shows one of its channels.
    pub(super) fn note_trashed_space(&self, space: Id<ambre_core::id::Space>) {
        let shown = self.pane.get_untracked().shown_channel();
        let place = shown.and_then(|channel| self.sidebar.with_untracked(|s| s.place_of(channel)));
        let owned = self.sidebar.with_untracked(|s| {
            let mut heads = s.space_heads().into_iter();
            heads.any(|h| h.space == space && h.is_owner())
        });
        if place.and_then(ChannelPlace::space) == Some(space) && !owned {
            let name = untrack(|| self.space_name(space));
            self.gone.set(Some(Gone::Space { name }));
        }
    }
}

/// The menu of a channel (`MURMURE-979`). The name in the header opens it, and
/// so does a right click or the menu key on a row of the sidebar. `on_setting`
/// carries a mute and a show to the account.
#[component]
pub fn ChannelMenu(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    on_setting: Callback<SettingChange>,
) -> impl IntoView {
    let at = relay.channel_menu;
    let menu_ref = NodeRef::<leptos::html::Div>::new();
    // An opened menu takes the focus, so the keys reach it (`CHROME-026`).
    Effect::new(move |_| {
        if let Some(menu) = menu_ref.get() {
            ambre_chrome::focus_first_item(&menu);
        }
    });
    let close = move || at.set(None);
    let run = move |channel: Id<Channel>, act: ChannelAct| {
        let (muting, visibility) = relay
            .sidebar
            .with_untracked(|s| (s.prefs().muting(channel), s.prefs().visibility(channel)));
        let command = match act {
            ChannelAct::Members => {
                let command = relay.select(channel);
                relay.pane.set(MurmurePane::Members { channel });
                command
            }
            ChannelAct::Pins => relay.show_pins(channel),
            ChannelAct::Name => relay.ask_name(channel),
            ChannelAct::Place => relay.ask_placing(channel),
            ChannelAct::Mute => {
                let level = match muting {
                    Muting::Heard => NotifyLevel::Mentions,
                    Muting::Muted => NotifyLevel::All,
                };
                on_setting.run(SettingChange::ChannelLevel(channel, level));
                None
            }
            ChannelAct::Hide => {
                match visibility {
                    ChannelVisibility::Shown => relay.hiding.set(Some(channel)),
                    ChannelVisibility::Hidden => on_setting.run(SettingChange::ChannelVisibility(
                        channel,
                        ChannelVisibility::Shown,
                    )),
                }
                None
            }
            ChannelAct::Leave => relay.ask_to_leave(channel),
            ChannelAct::Delete => {
                relay.ask_to_delete(channel);
                None
            }
        };
        if let Some(command) = command {
            send.run(command);
        }
    };
    let rows = move || {
        let channel = at.get()?.channel;
        let (muting, visibility) = relay
            .sidebar
            .with(|s| (s.prefs().muting(channel), s.prefs().visibility(channel)));
        let place = relay.sidebar.with(|s| s.place_of(channel));
        let rows = relay
            .channel_acts(channel)
            .into_iter()
            .map(|act| {
                let (icon, label) = match act {
                    ChannelAct::Members => ("murmure-i-users", ambre_commands::tr!("Members")),
                    ChannelAct::Pins => ("murmure-i-pin", ambre_commands::tr!("Pinned messages")),
                    ChannelAct::Mute => match muting {
                        Muting::Heard => ("murmure-i-bell", ambre_commands::tr!("Mute")),
                        Muting::Muted => ("murmure-i-bell", ambre_commands::tr!("Unmute")),
                    },
                    ChannelAct::Hide => match visibility {
                        ChannelVisibility::Shown => {
                            ("murmure-i-eye-off", ambre_commands::tr!("Hide"))
                        }
                        ChannelVisibility::Hidden => {
                            ("murmure-i-eye-off", ambre_commands::tr!("Show"))
                        }
                    },
                    // The dots say that a question comes.
                    ChannelAct::Place => (
                        "murmure-i-tag",
                        ambre_commands::tr!("Topic and category..."),
                    ),
                    ChannelAct::Name => (
                        "murmure-i-pencil",
                        ambre_commands::tr!("Name this conversation..."),
                    ),
                    ChannelAct::Leave => (
                        "murmure-i-leave",
                        match place {
                            Some(ChannelPlace::Direct) => {
                                ambre_commands::tr!("Leave conversation...")
                            }
                            Some(ChannelPlace::Private(_)) => {
                                ambre_commands::tr!("Leave channel...")
                            }
                            Some(ChannelPlace::Public(_)) | None => {
                                ambre_commands::tr!("Leave channel")
                            }
                        },
                    ),
                    ChannelAct::Delete => {
                        ("murmure-i-trash", ambre_commands::tr!("Delete channel"))
                    }
                };
                let count = (act == ChannelAct::Pins)
                    .then(|| relay.pins.with(|p| p.count(channel)))
                    .filter(|count| !count.is_zero());
                let word = match act {
                    ChannelAct::Members => "members",
                    ChannelAct::Pins => "pins",
                    ChannelAct::Name => "name",
                    ChannelAct::Place => "place",
                    ChannelAct::Mute => "mute",
                    ChannelAct::Hide => "hide",
                    ChannelAct::Leave => "leave",
                    ChannelAct::Delete => "delete",
                };
                view! {
                    {(act == ChannelAct::Leave).then(|| view! { <hr /> })}
                    <button
                        r#type="button"
                        role="menuitem"
                        class="murmure-channel-act"
                        data-act=word
                        on:click=move |_| run(channel, act)
                    >
                        <span class=icon aria-hidden="true"></span>
                        {label}
                        {count.map(|count| view! { <small>{count.get()}</small> })}
                    </button>
                }
            })
            .collect_view();
        Some(rows)
    };
    view! {
        <Show when=move || at.with(Option::is_some)>
            <div class="murmure-space-backdrop" on:pointerdown=move |_| close()></div>
            <div
                class="murmure-space-menu murmure-channel-menu"
                style:--menu-top=move || format!("{}px", at.get().map_or(0.0, |a| a.top.get()))
                style:--menu-left=move || format!("{}px", at.get().map_or(0.0, |a| a.left.get()))
                role="menu"
                aria-label=ambre_commands::tr!("Channel")
                node_ref=menu_ref
                on:click=move |_| close()
                on:keydown=move |ev| {
                    if let Some(menu) = menu_ref.get_untracked() {
                        ambre_chrome::on_menu_keydown(&ev, &menu, close);
                    }
                }
            >
                <span class="murmure-space-grab" aria-hidden="true"></span>
                {rows}
            </div>
        </Show>
    }
}

impl MurmureRelay {
    /// The region a phone shows alone: the page of a deleted channel comes
    /// before the list its reader falls back to (`MURMURE-981`). So does the
    /// page of a link that opens nothing.
    pub fn focus(self) -> ambre_chrome::ShellRegion {
        use crate::ui::message_link::LinkAnswer;
        let link_page = self.arriving.get().is_some_and(|link| {
            matches!(
                self.sidebar.with(|s| s.answer_link(link.channel)),
                LinkAnswer::Refused | LinkAnswer::Join { .. }
            )
        });
        if link_page || self.gone.with(Option::is_some) {
            return ambre_chrome::ShellRegion::Content;
        }
        super::focus_of(self.pane.get())
    }
}

/// The page in place of a channel an owner deleted while it showed
/// (`MURMURE-981`), or of a direct message the user left (`MURMURE-991`). It
/// goes once the user opens another channel.
#[component]
pub fn GonePage(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    Effect::new(move |_| {
        if relay.pane.get().shown_channel().is_some() && relay.gone.with_untracked(Option::is_some)
        {
            relay.gone.set(None);
        }
    });
    move || {
        relay.gone.get().map(|gone| {
            let (mark, writes) = match &gone {
                Gone::Direct { only, .. } => ("murmure-i-leave", *only),
                Gone::Space { .. } | Gone::Channel { .. } => ("murmure-i-trash", None),
            };
            let (title, hint) = match gone {
                Gone::Direct { name, .. } => (
                    ambre_commands::tr!("You left the conversation").to_owned(),
                    ambre_commands::trf!(
                        "Write to {name} again and a new one starts, with an empty history.",
                        name = name
                    ),
                ),
                Gone::Space { name } => (
                    ambre_commands::trf!("The owner deleted {name}", name = name),
                    ambre_commands::tr!("It can come back for 30 days. Ask one of its owners.")
                        .to_owned(),
                ),
                Gone::Channel {
                    name,
                    space,
                    visibility: Visibility::Public,
                } => (
                    ambre_commands::trf!("The owner deleted {name}", name = name),
                    ambre_commands::trf!(
                        "It can come back for 30 days. Ask an owner of {space}.",
                        space = space
                    ),
                ),
                Gone::Channel { name, .. } => (
                    ambre_commands::trf!("The owner deleted {name}", name = name),
                    ambre_commands::tr!("It can come back for 30 days. Ask one of its owners.")
                        .to_owned(),
                ),
            };
            view! {
                <section class="murmure-ready murmure-gone" role="status">
                    <div class="murmure-ready-card">
                        <span class=mark aria-hidden="true"></span>
                        <h2>{title}</h2>
                        <p>{hint}</p>
                        {writes.map(|user| super::direct::write_to(relay, send, user))}
                        // A phone shows this page in place of the list.
                        <button
                            r#type="button"
                            class="ambre-btn-secondary murmure-gone-back"
                            on:click=move |_| relay.gone.set(None)
                        >
                            {ambre_commands::tr!("Back")}
                        </button>
                    </div>
                </section>
            }
        })
    }
}
