//! The list of the pinned messages of the channel shown, and the notices of a
//! pin (`features/ambre-spec-murmure-pins.md section 4`).

use super::MurmureRelay;
use crate::message::{LogicCommand, MurmureCommand, MurmureEvent, PinAnswer, PinShown, PinView};
use crate::ui::pins::{PinRight, Pinning, words_of};
use crate::ui::view::WindowWidth;
use crate::{MessageRef, MurmurePane};
use ambre_bus::{ChannelPlace, UiEvent};
use ambre_chrome::{Show, ToastAction, ToastKind, Toasts};
use ambre_core::id::{Channel, Id, Message};
use leptos::prelude::*;

/// The pinned messages of the channel shown, newest first (`MURMURE-345`).
/// Showing them moves no read cursor (`MURMURE-347`). A viewer reads the list
/// and unpins nothing.
#[component]
pub fn PinList(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    #[prop(into)] width: Signal<WindowWidth>,
) -> impl IntoView {
    let channel = Memo::new(move |_| match relay.pane.get() {
        MurmurePane::Pins { channel } => Some(channel),
        _ => None,
    });
    Effect::new(move |_| {
        if let Some(channel_id) = channel.get() {
            send.run(LogicCommand::Channel {
                channel_id,
                command: MurmureCommand::ListPins,
            });
        }
    });
    let count = move || {
        channel
            .get()
            .map_or(0, |c| relay.pins.with(|p| p.count(c).get()))
    };
    let rows = move || {
        let channel = channel.get()?;
        let right = relay.pin_right(channel);
        // The names of the members arrive after the pins.
        relay.members.track();
        let rows = relay.pins.with(|pins| {
            let pins = pins.of(channel).iter();
            pins.map(|pin| pin_row(relay, send, width, channel, pin, right))
                .collect_view()
        });
        Some(rows)
    };
    view! {
        <div class="murmure-pins">
            <div class="murmure-thread-header">
                <h2 class="murmure-thread-title">
                    {ambre_commands::tr!("Pinned")}
                    <span class="murmure-thread-channel">
                        {move || Some(count()).filter(|count| *count > 0)}
                    </span>
                </h2>
                <ambre_chrome::IconButton
                    icon=icondata::LuX
                    label=Signal::stored(ambre_commands::tr!("Close the pinned messages").to_owned())
                    look=ambre_chrome::IconLook::Ghost
                    size=ambre_chrome::ControlSize::Large
                    class="murmure-thread-close"
                    on_press=Callback::new(move |()| relay.pane.update(|p| *p = p.back()))
                />
            </div>
            <Show
                when=move || { count() > 0 }
                fallback=move || view! {
                    <div class="murmure-pins-empty">
                        <span class="murmure-i-pin" aria-hidden="true"></span>
                        <b>{ambre_commands::tr!("Nothing is pinned")}</b>
                        <span>
                            {ambre_commands::tr!("Pin the messages people look for again: a decision, a date, a link.")}
                        </span>
                    </div>
                }
            >
                <ul aria-label=ambre_commands::tr!("Pinned messages")>{rows}</ul>
            </Show>
        </div>
    }
}

/// One pinned message, with the way to its place and its unpin.
fn pin_row(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    width: Signal<WindowWidth>,
    channel: Id<Channel>,
    pin: &PinView,
    right: PinRight,
) -> impl IntoView + use<> {
    let at = MessageRef {
        segment: pin.pin.segment,
        message: pin.pin.message,
    };
    let words = words_of(&pin.shown);
    let head = match &pin.shown {
        PinShown::Message(message) => {
            let author = message.author;
            Some(view! {
                <div class="murmure-pin-head">
                    {relay.member_name(author).map(|name| {
                        let color = ambre_draw::peer_rgb(&author);
                        let shown = name.as_str().to_owned();
                        view! {
                            <ambre_chrome::Avatar name=name color=color user=Some(author) />
                            <b>{shown}</b>
                        }
                    })}
                    <span>{ambre_chrome::moment_of(message.ts)}</span>
                </div>
            })
        }
        PinShown::Loading | PinShown::Unreadable => None,
    };
    let show = move |_| {
        for command in relay.show_message(channel, at, width.get_untracked()) {
            send.run(command);
        }
    };
    view! {
        <li class="murmure-pinned">
            {head}
            <p class="murmure-pin-text">{words}</p>
            <div class="murmure-pin-acts">
                <button r#type="button" class="murmure-pin-show" on:click=show>
                    {ambre_commands::tr!("Show in the channel")}
                </button>
                {(right == PinRight::Granted).then(|| view! {
                    <button
                        r#type="button"
                        class="murmure-pin-unpin"
                        on:click=move |_| send.run(unpin(channel, at.message))
                    >
                        {ambre_commands::tr!("Unpin")}
                    </button>
                })}
            </div>
        </li>
    }
}

/// The command that takes the pin of `message` away.
pub(super) fn unpin(channel_id: Id<Channel>, message: Id<Message>) -> LogicCommand {
    LogicCommand::Channel {
        channel_id,
        command: MurmureCommand::Unpin { message },
    }
}

/// Say what came of a pin. A message pinned offers its undo, and a channel at
/// its cap the way to its list (`MURMURE-341`).
pub fn notify_pin<S>(
    toasts: Toasts,
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    ev: &UiEvent<S, crate::message::Murmure>,
) {
    let UiEvent::Channel {
        channel_id,
        event: MurmureEvent::PinAnswered { message, answer },
    } = ev
    else {
        return;
    };
    let (channel, message) = (*channel_id, *message);
    match answer {
        PinAnswer::Pinned => {
            toasts.raise_with_action(
                ToastKind::Success,
                pinned_words(relay, channel),
                ToastAction {
                    label: ambre_commands::tr!("Undo").to_owned(),
                    run: Callback::new(move |()| send.run(unpin(channel, message))),
                },
            );
        }
        PinAnswer::Full => {
            toasts.raise_with_action(
                ToastKind::Warning,
                full_words(relay, channel),
                ToastAction {
                    label: ambre_commands::tr!("Show pins").to_owned(),
                    run: Callback::new(move |()| {
                        if let Some(command) = relay.show_pins(channel) {
                            send.run(command);
                        }
                    }),
                },
            );
        }
        PinAnswer::Refused => {
            toasts.warning(ambre_commands::tr!("This message could not be pinned."));
        }
    }
}

/// The name of `channel` with its hash, `None` for a direct message.
fn hashed(relay: MurmureRelay, channel: Id<Channel>) -> Option<String> {
    let direct = relay.sidebar.with_untracked(|s| s.is_direct(channel));
    let name = relay.name_of(channel).filter(|_| !direct)?;
    Some(format!("#{}", name.as_str()))
}

fn pinned_words(relay: MurmureRelay, channel: Id<Channel>) -> String {
    match hashed(relay, channel) {
        Some(name) => ambre_commands::trf!("Pinned for everyone in {}.", name),
        None => ambre_commands::tr!("Pinned for everyone here.").to_owned(),
    }
}

fn full_words(relay: MurmureRelay, channel: Id<Channel>) -> String {
    let count = relay.pins.with_untracked(|p| p.count(channel).get());
    match hashed(relay, channel) {
        Some(name) => ambre_commands::trf!(
            "{count} messages are pinned in {name}. Unpin one first.",
            count = count,
            name = name
        ),
        None => ambre_commands::trf!("{} messages are pinned here. Unpin one first.", count),
    }
}

impl MurmureRelay {
    /// Whether the user pins in `channel`.
    pub(super) fn pin_right(&self, channel: Id<Channel>) -> PinRight {
        let Some(place) = self.sidebar.with(|s| s.place_of(channel)) else {
            return PinRight::Denied;
        };
        PinRight::at(place, self.space_role(place), self.own_role(channel))
    }

    /// What the menu of `target` offers of its pin.
    pub(super) fn pinning(&self, target: &crate::ui::commands::MessageTarget) -> Pinning {
        let right = self.pin_right(target.channel);
        self.pins.with(|pins| pins.offered(target, right))
    }

    /// The role of the user on the space of `place`, `None` while unknown.
    pub(super) fn space_role(&self, place: ChannelPlace) -> Option<ambre_bus::Role> {
        let space = place.space()?;
        let heads = self.sidebar.with(crate::Sidebar::space_heads);
        heads.into_iter().find(|head| head.space == space)?.role
    }

    /// The role of the user on `channel`, `None` while unknown.
    pub(super) fn own_role(&self, channel: Id<Channel>) -> Option<ambre_bus::Role> {
        let me = self.me.get();
        self.channel_members.with(|held| {
            let rows = held.get(&channel)?;
            rows.iter().find(|m| Some(m.user_id) == me).map(|m| m.role)
        })
    }

    /// Open the pinned messages of `channel`, beside it.
    pub(super) fn show_pins(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        let command = self.select(channel);
        self.pane.set(MurmurePane::Pins { channel });
        command
    }

    /// Show the message at `at` in `channel`, as a link shows it. The list of
    /// pins stays beside the channel where the window has room.
    fn show_message(
        &self,
        channel: Id<Channel>,
        at: MessageRef,
        width: WindowWidth,
    ) -> Vec<LogicCommand> {
        let mut commands = self.seek_message(channel, at, None);
        match width {
            WindowWidth::Narrow => commands.extend(self.select(channel)),
            WindowWidth::Desktop => {}
        }
        // The channel opens before the seek.
        commands.reverse();
        commands
    }
}
