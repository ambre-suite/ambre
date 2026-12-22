//! The mute, the hide and the show of the channel the header names (the
//! Murmure sidebar spec, mute and hide). Each writes one entry of the user
//! settings, and none touches the membership of the channel.

use super::MurmureRelay;
use crate::message::{LogicCommand, SpaceCommand};
use ambre_bus::ChannelPlace;
use ambre_client_core::{ChannelVisibility, Muting, NotifyLevel, SettingChange};
use ambre_core::Flag as _;
use ambre_core::StaticKey;
use ambre_core::id::{Channel, Id};
use leptos::prelude::*;

/// The mute toggle and the hide control of the channel shown, beside the
/// other tools of its header. A press of the mute sends the level of the
/// channel at once: mentions, or all once muted (`MURMURE-278`,
/// `MURMURE-915`). The hide opens a dialog first (`MURMURE-282`), and the show
/// of a hidden channel sends at once (`MURMURE-916`). `on_setting` carries
/// each change to the account; `send` carries the leave the dialog offers.
#[component]
pub fn ChannelQuiet(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    on_setting: Callback<SettingChange>,
) -> impl IntoView {
    let shown = Memo::new(move |_| relay.pane.get().shown_channel());
    let muting = Signal::derive(move || {
        shown
            .get()
            .map(|channel| relay.sidebar.with(|s| s.prefs().muting(channel)))
            .unwrap_or_default()
    });
    let visibility = Signal::derive(move || {
        shown
            .get()
            .map(|channel| relay.sidebar.with(|s| s.prefs().visibility(channel)))
            .unwrap_or_default()
    });
    let asking = RwSignal::new(None::<Id<Channel>>);
    let mute = move |()| {
        let Some(channel) = shown.get_untracked() else {
            return;
        };
        let level = match muting.get_untracked() {
            Muting::Heard => NotifyLevel::Mentions,
            Muting::Muted => NotifyLevel::All,
        };
        on_setting.run(SettingChange::ChannelLevel(channel, level));
    };
    let hide = move |()| {
        let Some(channel) = shown.get_untracked() else {
            return;
        };
        match visibility.get_untracked() {
            ChannelVisibility::Shown => asking.set(Some(channel)),
            ChannelVisibility::Hidden => on_setting.run(SettingChange::ChannelVisibility(
                channel,
                ChannelVisibility::Shown,
            )),
        }
    };
    let mute_label = Signal::derive(move || {
        match muting.get() {
            Muting::Heard => ambre_commands::tr!("Mute the channel", "Rendre le canal muet"),
            Muting::Muted => ambre_commands::tr!("Unmute the channel", "R\u{e9}activer le canal"),
        }
        .to_owned()
    });
    let hide_label = Signal::derive(move || {
        match visibility.get() {
            ChannelVisibility::Shown => {
                ambre_commands::tr!("Hide from the sidebar", "Masquer de la barre lat\u{e9}rale")
            }
            ChannelVisibility::Hidden => {
                ambre_commands::tr!(
                    "Show in the sidebar",
                    "Afficher dans la barre lat\u{e9}rale"
                )
            }
        }
        .to_owned()
    });
    view! {
        <Show when=move || shown.with(Option::is_some)>
            <ambre_chrome::IconButton
                icon=Signal::derive(move || match muting.get() {
                    Muting::Heard => icondata::LuBell,
                    Muting::Muted => icondata::LuBellOff,
                })
                label=mute_label
                look=ambre_chrome::IconLook::Ghost
                size=ambre_chrome::ControlSize::Large
                class="murmure-mute-toggle"
                pressed=Some(Signal::derive(move || {
                    ambre_chrome::Pressed::from_bool(muting.get() == Muting::Muted)
                }))
                on_press=Callback::new(mute)
            />
            <ambre_chrome::IconButton
                icon=Signal::derive(move || match visibility.get() {
                    ChannelVisibility::Shown => icondata::LuEyeOff,
                    ChannelVisibility::Hidden => icondata::LuEye,
                })
                label=hide_label
                look=ambre_chrome::IconLook::Ghost
                size=ambre_chrome::ControlSize::Large
                class="murmure-hide-toggle"
                on_press=Callback::new(hide)
            />
        </Show>
        <HideConfirm relay=relay send=send on_setting=on_setting asking=asking />
    }
}

/// The dialog a hide opens (`MURMURE-282`). It says that the user stays a
/// member and still receives the channel, and offers to leave instead. A
/// direct message belongs to no space, so it offers no leave. Hide sends the
/// visibility alone (`MURMURE-283`); Cancel, Escape and the backdrop send
/// nothing.
#[component]
fn HideConfirm(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    on_setting: Callback<SettingChange>,
    asking: RwSignal<Option<Id<Channel>>>,
) -> impl IntoView {
    let open = RwSignal::new(ambre_chrome::Openness::Closed);
    Effect::new(move |_| {
        open.set(ambre_chrome::Openness::from_bool(
            asking.with(Option::is_some),
        ))
    });
    let cancel = move || asking.set(None);
    let space = move || {
        asking.get().and_then(|channel| {
            relay.sidebar.with(|s| match s.place_of(channel) {
                Some(ChannelPlace::Public(space) | ChannelPlace::Private(space)) => Some(space),
                Some(ChannelPlace::Direct) | None => None,
            })
        })
    };
    let confirm = move |_| {
        if let Some(channel) = asking.get_untracked() {
            asking.set(None);
            on_setting.run(SettingChange::ChannelVisibility(
                channel,
                ChannelVisibility::Hidden,
            ));
        }
    };
    let leave = move |_| {
        let (Some(channel), Some(space_id)) = (asking.get_untracked(), space()) else {
            return;
        };
        asking.set(None);
        send.run(LogicCommand::Space {
            space_id,
            command: SpaceCommand::LeaveChannel {
                channel_id: channel,
            },
        });
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| cancel())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-hide")}
            label=ambre_commands::tr!("Hide this channel", "Masquer ce canal")
        >
            <h2>{ambre_commands::tr!("Hide this channel?", "Masquer ce canal\u{a0}?")}</h2>
            <p>{ambre_commands::tr!(
                "You stay a member, and still receive its messages. It shows again when someone mentions you.",
                "Vous restez membre, et recevez toujours ses messages. Il revient quand quelqu'un vous mentionne."
            )}</p>
            // Cancel comes first, so the focus the dialog opens on changes
            // nothing.
            <div class="ambre-dialog-actions">
                <button class="murmure-hide-cancel" on:click=move |_| cancel()>
                    {ambre_commands::tr!("Cancel", "Annuler")}
                </button>
                <Show when=move || space().is_some()>
                    <button class="ambre-btn-danger murmure-hide-leave" on:click=leave>
                        {ambre_commands::tr!("Leave instead", "Quitter plut\u{f4}t")}
                    </button>
                </Show>
                <button class="ambre-btn-primary murmure-hide-confirm" on:click=confirm>
                    {ambre_commands::tr!("Hide", "Masquer")}
                </button>
            </div>
        </ambre_chrome::Dialog>
    }
}
