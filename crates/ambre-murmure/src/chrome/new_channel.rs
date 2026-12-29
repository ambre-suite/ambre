//! The dialog that creates a channel, and the card of a private channel its
//! creator holds alone (the Murmure channels spec).

use super::{MurmureRelay, spaces};
use crate::message::{
    LogicCommand, MurmureEvent, PrivateChannelDraft, PublicChannelDraft, SpaceCommand,
};
use crate::ui::channel_form_state::{Ask, Msg, Offer, Reach, State};
use ambre_bus::{Authored, Instant};
use ambre_chrome::{ChoiceRow, ChoiceView, Openness, Show};
use ambre_core::id::{Channel, Id, Space};
use ambre_core::index::Pos;
use ambre_core::{Flag as _, StaticKey};
use leptos::prelude::*;

/// What the `+` of a group and the control of an empty space say.
pub(super) fn open_label(reach: Reach) -> &'static str {
    match reach {
        Reach::Public => ambre_commands::tr!("Create a channel"),
        Reach::Private => ambre_commands::tr!("Create a private channel"),
    }
}

/// The dialog that creates a channel (`MURMURE-969`). It asks who may read the
/// channel, and says what each answer means. It stays until the relay holds
/// the channel, so a refusal keeps the name typed (`MURMURE-970`). `now` stamps
/// the creation.
#[component]
pub fn NewChannelDialog(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    now: Callback<(), Instant<Authored>>,
) -> impl IntoView {
    let state = relay.new_channel;
    let shown = Memo::new(move |_| state.with(|s| s.space()));
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(shown.get().is_some())));
    let dismiss = move || relay.tell_new_channel(Msg::Dismissed);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some(ask) = relay.tell_new_channel(Msg::Submitted {
            channel: Id::<Channel>::mint(),
        }) {
            send.run(relay.create_channel(ask, now.run(())));
        }
    };
    let reach = Memo::new(move |_| state.with(State::reach));
    let picks = move || state.with(|s| s.offer() == Offer::Both);
    let on_pick = Callback::new(move |at: Pos<ChoiceRow>| {
        let reach = match at.to_usize() {
            0 => Reach::Public,
            _ => Reach::Private,
        };
        relay.tell_new_channel(Msg::ReachPicked(reach));
    });
    let selected = Signal::derive(move || {
        Some(Pos::<ChoiceRow>::from_usize(match reach.get() {
            Reach::Public => 0,
            Reach::Private => 1,
        }))
    });
    let who = move || {
        let space = shown.get()?;
        let name = relay.space_name(space);
        Some(match reach.get() {
            Reach::Public => (
                ambre_commands::trf!(
                    "Every member of {space} can find it, join it and read it.",
                    space = name
                ),
                ambre_commands::tr!("So can each person who joins the space later.").to_owned(),
            ),
            Reach::Private => (
                ambre_commands::tr!("Only you hold its key at first.").to_owned(),
                ambre_commands::trf!(
                    "Each person you invite then reads the whole channel, from its first message. The owners of {space} neither see it nor read it.",
                    space = name
                ),
            ),
        })
    };
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| { dismiss(); })
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-create-channel")}
        >
            <form class="murmure-new-channel" on:submit=submit>
                <h2>{ambre_commands::tr!("Create a channel")}</h2>
                <Show when=picks>
                    <ambre_chrome::SegmentBar
                        label=ambre_commands::tr!("Who can read the channel")
                        choices=vec![
                            ChoiceView::text(ambre_commands::tr!("Public")),
                            ChoiceView::text(ambre_commands::tr!("Private")),
                        ]
                        selected=selected
                        on_pick=on_pick
                    />
                </Show>
                <label class="murmure-field" data-refused=move || state.with(State::is_refused).then_some("true")>
                    <span>{ambre_commands::tr!("Name")}</span>
                    <input
                        class="murmure-new-channel-field"
                        r#type="text"
                        autocomplete="off"
                        autofocus=true
                        placeholder=ambre_commands::tr!("new-channel")
                        prop:value=move || state.with(|s| s.name().to_owned())
                        on:input=move |ev| { relay.tell_new_channel(Msg::NameTyped(event_target_value(&ev))); }
                        on:keydown=move |ev| ambre_chrome::enter_submits(&ev)
                    />
                </label>
                <Show when=move || state.with(State::is_refused)>
                    <p class="murmure-join-note" data-tone="refused" role="alert">
                        {ambre_commands::tr!("The channel was not created. Check the connection, then try again.")}
                    </p>
                </Show>
                {move || who().map(|(first, then)| view! {
                    <p class="murmure-create-who">
                        <span
                            class="murmure-entry-icon"
                            data-kind=match reach.get() {
                                Reach::Public => "public",
                                Reach::Private => "private",
                            }
                            aria-hidden="true"
                        ></span>
                        <span><b>{first}</b>" "{then}</span>
                    </p>
                })}
                <Show when=move || !picks()>
                    <p class="murmure-create-hint">{ambre_commands::tr!(
                        "Only an owner or an editor of the space creates a public channel."
                    )}</p>
                </Show>
                <div class="ambre-dialog-actions">
                    <button r#type="button" class="murmure-new-channel-cancel" on:click=move |_| { dismiss(); }>
                        {ambre_commands::tr!("Cancel")}
                    </button>
                    <button
                        r#type="submit"
                        class="ambre-btn-primary"
                        prop:disabled=move || !state.with(State::can_submit)
                    >
                        {move || match reach.get() {
                            Reach::Public => ambre_commands::tr!("Create public channel"),
                            Reach::Private => ambre_commands::tr!("Create private channel"),
                        }}
                    </button>
                </div>
            </form>
        </ambre_chrome::Dialog>
    }
}

/// The card of a private channel just created, while its creator is alone in
/// it and nobody wrote (`MURMURE-971`). It offers the next step, and leaves the
/// composer under it free.
#[component]
pub fn ChannelReady(relay: MurmureRelay) -> impl IntoView {
    let ready = Memo::new(move |_| {
        let channel = relay.fresh.get()?;
        (relay.pane.get().shown_channel() == Some(channel)).then_some(channel)
    });
    move || {
        let channel = ready.get()?;
        let name = relay
            .sidebar
            .with(|s| s.name_of(channel))
            .map(ambre_core::Validated::into_string)
            .unwrap_or_default();
        Some(view! {
            <section
                class="murmure-ready murmure-channel-ready"
                aria-label=name.clone()
                style:bottom=move || format!("{}px", relay.cap_band.get().get())
            >
                <div class="murmure-ready-card">
                    <h2>{ambre_commands::trf!("{name} is ready", name = name)}</h2>
                    <p>{ambre_commands::tr!("Only you hold its key. Invite the people who should read it.")}</p>
                    <button
                        r#type="button"
                        class="ambre-btn-primary murmure-ready-invite"
                        on:click=move |_| relay.invite_open.set(Openness::Open)
                    >
                        {ambre_commands::tr!("Invite someone")}
                    </button>
                </div>
            </section>
        })
    }
}

impl MurmureRelay {
    /// Open the dialog that creates a channel in `space`, on `reach`. The role
    /// of the user on the space decides what it offers.
    pub(super) fn open_new_channel(&self, space: Id<Space>, reach: Reach) {
        let admin = self.sidebar.with_untracked(|s| {
            s.space_heads()
                .iter()
                .any(|head| head.space == space && head.is_admin())
        });
        let offer = if admin {
            Offer::Both
        } else {
            Offer::PrivateAlone
        };
        self.tell_new_channel(Msg::Opened {
            space,
            offer,
            reach,
        });
    }

    /// Tell the dialog what happened, and answer what it asks for.
    pub(super) fn tell_new_channel(&self, msg: Msg) -> Option<Ask> {
        self.new_channel.try_update(|s| s.update(msg)).flatten()
    }

    /// The creation `ask` names, stamped `now`. A public channel comes last in
    /// its catalogue (`MURMURE-584`).
    fn create_channel(&self, ask: Ask, now: Instant<Authored>) -> LogicCommand {
        let Ask::Create {
            space,
            channel,
            reach,
            name,
        } = ask;
        let command = match reach {
            Reach::Public => SpaceCommand::CreatePublicChannel {
                draft: PublicChannelDraft {
                    channel_id: channel,
                    name,
                    topic: None,
                    category: None,
                    position: self.sidebar.with_untracked(|s| s.next_position(space)),
                },
                now,
            },
            Reach::Private => SpaceCommand::CreatePrivateChannel {
                draft: PrivateChannelDraft {
                    channel_id: channel,
                    name,
                },
                now,
            },
        };
        LogicCommand::Space {
            space_id: space,
            command,
        }
    }

    /// The relay holds `channel`. One this dialog made private is held by its
    /// creator alone, so its card shows.
    pub(super) fn channel_created(&self, channel: Id<Channel>) {
        if self
            .new_channel
            .with_untracked(|s| s.awaits(channel) == Some(Reach::Private))
        {
            self.fresh.set(Some(channel));
        }
        self.tell_new_channel(Msg::Created(channel));
    }

    /// Take the card of a new channel away once someone else is in it, or once
    /// a message is.
    pub(super) fn settle_fresh(&self, channel: Id<Channel>, event: &MurmureEvent) {
        if self.fresh.get_untracked() != Some(channel) {
            return;
        }
        let settled = match event {
            MurmureEvent::Members { members } => members.len() > 1,
            MurmureEvent::Messages { messages, .. } => !messages.is_empty(),
            MurmureEvent::Left | MurmureEvent::Trashed | MurmureEvent::OpenFailed => true,
            _ => false,
        };
        if settled {
            self.fresh.set(None);
        }
    }

    /// The name of `space` as the page shows it.
    pub fn space_name(&self, space: Id<Space>) -> String {
        self.sidebar
            .with(|s| {
                s.space_heads()
                    .iter()
                    .find(|h| h.space == space)
                    .map(spaces::head_name)
            })
            .unwrap_or_default()
    }
}
