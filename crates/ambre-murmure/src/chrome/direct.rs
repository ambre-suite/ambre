//! The dialog that names a direct message, and the line in the place of its
//! composer once nobody else reads it (the Murmure channels spec).

use super::MurmureRelay;
use crate::message::{LogicCommand, MurmureCommand};
use crate::ui::channel_menu::Gone;
use crate::ui::direct_name_form_state::{Ask, Msg, State};
use crate::ui::sidebar::Company;
use crate::{MurmurePane, Region};
use ambre_chrome::{Openness, PaletteKey};
use ambre_core::id::{Channel, Id, User};
use ambre_core::{Flag as _, StaticKey, Validated};
use leptos::prelude::*;

impl MurmureRelay {
    /// Note who else is in `channel`, as its open lists `members`. It reads the
    /// list before this one, which names who left (`MURMURE-990`).
    pub(super) fn note_company(&self, channel: Id<Channel>, members: &[ambre_bus::MemberInfo]) {
        let Some(me) = self.me.get_untracked() else {
            return;
        };
        let others = |rows: &[ambre_bus::MemberInfo]| -> Vec<Id<User>> {
            let rows = rows.iter().map(|m| m.user_id);
            rows.filter(|user| *user != me).collect()
        };
        let before = self
            .channel_members
            .with_untracked(|m| m.get(&channel).map(|rows| others(rows)));
        self.sidebar
            .update(|s| s.set_others(channel, &before.unwrap_or_default(), &others(members)));
    }

    /// Keep what the page says once the user left the direct message
    /// `channel`, when the page shows it.
    pub(super) fn note_left_direct(&self, channel: Id<Channel>) {
        if self.pane.get_untracked().shown_channel() != Some(channel) {
            return;
        }
        let me = self.me.get_untracked();
        let Some((name, company)) = self.sidebar.with_untracked(|s| {
            let people = s.people_of(channel).or_else(|| s.name_of(channel));
            s.is_direct(channel)
                .then(|| (people.map(Validated::into_string), s.company(channel)))
        }) else {
            return;
        };
        let only = match company {
            Company::Left(who) => who,
            Company::Kept => self.channel_members.with_untracked(|m| {
                let mut others = m.get(&channel)?.iter().map(|m| m.user_id);
                let first = others.by_ref().find(|user| Some(*user) != me)?;
                others.all(|user| Some(user) == me).then_some(first)
            }),
        };
        self.gone.set(Some(Gone::Direct {
            name: name.unwrap_or_else(|| ambre_commands::tr!("them").to_owned()),
            only,
        }));
    }

    /// Who else is in the channel the pane shows.
    pub fn shown_company(&self) -> Memo<Company> {
        let (pane, sidebar) = (self.pane, self.sidebar);
        Memo::new(move |_| {
            pane.get()
                .shown_channel()
                .map(|channel| sidebar.with(|s| s.company(channel)))
                .unwrap_or_default()
        })
    }

    /// Whether the page shows a conversation nobody else reads: a direct
    /// message everybody else left, or the page of what is gone. The header
    /// then offers no invite, no call and no search (`MURMURE-1006`).
    pub fn shown_shut(&self) -> Memo<bool> {
        let relay = *self;
        Memo::new(move |_| relay.reads_shut())
    }

    /// [`Self::shown_shut`], read in place.
    pub(super) fn reads_shut(&self) -> bool {
        self.gone.with(Option::is_some)
            || self
                .pane
                .get()
                .shown_channel()
                .is_some_and(|c| self.sidebar.with(|s| s.company(c)) != Company::Kept)
    }

    /// Whether `region` shows a direct message everybody else left.
    pub fn shuts(&self, region: Region) -> bool {
        let pane = self.pane.get_untracked();
        let shown = match region {
            Region::Channel => true,
            Region::Thread => matches!(pane, MurmurePane::Thread { .. }),
        };
        shown
            && pane
                .shown_channel()
                .is_some_and(|c| self.sidebar.with_untracked(|s| s.company(c)) != Company::Kept)
    }

    /// Open the dialog that names `channel`, which opens first: the engine
    /// names an open channel alone.
    pub(super) fn ask_name(&self, channel: Id<Channel>) -> Option<LogicCommand> {
        let open = self.select(channel);
        let name = self.sidebar.with_untracked(|s| s.given_name(channel));
        self.direct_name.update(|s| {
            s.update(Msg::Opened { channel, name });
        });
        open
    }
}

/// The mark of a direct message everybody else left, beside its name.
pub(super) fn left_mark(company: Company) -> Option<impl IntoView> {
    (company != Company::Kept).then(|| {
        view! { <span class="murmure-left">{ambre_commands::tr!(ctxt = "direct message", "left")}</span> }
    })
}

/// The button that writes to `user` again, in a new direct message. Absent for
/// one who shares no space with the user. It comes with the members of the
/// spaces, which a page that just loaded gets after the direct message.
pub(super) fn write_to(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    user: Id<User>,
) -> impl IntoView {
    let choose = move |_| {
        if let Some(command) = relay.choose(PaletteKey::Member(user)) {
            send.run(command);
        }
    };
    move || {
        relay.members.track();
        let name = relay.member_name(user)?;
        Some(view! {
            <button r#type="button" class="ambre-btn-primary murmure-write-to" on:click=choose>
                {ambre_commands::trf!("Message {name}", name = name.as_str())}
            </button>
        })
    }
}

/// The line in the place of the composer of `region`, in a direct message
/// everybody else left (`MURMURE-990`). A message there would reach nobody.
#[component]
pub fn DirectAlone(
    relay: MurmureRelay,
    send: Callback<LogicCommand>,
    region: Region,
) -> impl IntoView {
    let company = relay.shown_company();
    let ready = relay.ready_space();
    move || {
        let Company::Left(who) = company.get() else {
            return None;
        };
        if ready.with(Option::is_some) {
            return None;
        }
        Some(view! {
            <div
                class="murmure-alone"
                role="status"
                data-region=match region {
                    Region::Channel => "channel",
                    Region::Thread => "thread",
                }
            >
                <p>{ambre_commands::tr!(
                    "Nobody else is here to read a message. You are the only one who can read this conversation."
                )}</p>
                {who.filter(|_| region == Region::Channel).map(|user| write_to(relay, send, user))}
            </div>
        })
    }
}

/// The dialog that names a direct message (`MURMURE-992`).
#[component]
pub fn DirectNameDialog(relay: MurmureRelay, send: Callback<LogicCommand>) -> impl IntoView {
    let state = relay.direct_name;
    let shown = Memo::new(move |_| state.with(State::channel));
    let open = RwSignal::new(Openness::Closed);
    Effect::new(move |_| open.set(Openness::from_bool(shown.get().is_some())));
    let tell = move |msg| state.try_update(|s| s.update(msg)).flatten();
    let dismiss = move || {
        tell(Msg::Dismissed);
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if let Some(Ask::Name { channel, name }) = tell(Msg::Submitted) {
            send.run(LogicCommand::Channel {
                channel_id: channel,
                command: MurmureCommand::Name { name },
            });
        }
    };
    let people = move || {
        let channel = shown.get()?;
        relay
            .sidebar
            .with(|s| s.people_of(channel))
            .map(Validated::into_string)
    };
    let long = Memo::new(move |_| state.with(State::is_too_long));
    view! {
        <ambre_chrome::Dialog
            open=open
            on_close=Callback::new(move |()| dismiss())
            class={StaticKey::<ambre_core::CssClasses>::new("murmure-name-direct")}
        >
            <form class="murmure-new-channel" on:submit=submit>
                <h2>{ambre_commands::tr!("Name this conversation")}</h2>
                <label class="murmure-field" data-refused=move || long.get().then_some("true")>
                    <span>{ambre_commands::tr!("Name")}</span>
                    <input
                        class="murmure-new-channel-field"
                        r#type="text"
                        autocomplete="off"
                        autofocus=true
                        placeholder=people
                        prop:value=move || state.with(|s| s.text().to_owned())
                        on:input=move |ev| { tell(Msg::Typed(event_target_value(&ev))); }
                        on:keydown=move |ev| ambre_chrome::enter_submits(&ev)
                    />
                </label>
                {move || long.get().then(|| view! {
                    <p class="murmure-join-note" data-tone="refused" role="alert">
                        {ambre_commands::tr!("This name is too long.")}
                    </p>
                })}
                <p class="murmure-create-hint">{ambre_commands::tr!(
                    "Everyone in the conversation sees this name. Leave it empty to show the people instead."
                )}</p>
                <div class="ambre-dialog-actions">
                    <button r#type="button" class="murmure-new-channel-cancel" on:click=move |_| dismiss()>
                        {ambre_commands::tr!("Cancel")}
                    </button>
                    <button r#type="submit" class="ambre-btn-primary" prop:disabled=move || long.get()>
                        {ambre_commands::tr!("Save")}
                    </button>
                </div>
            </form>
        </ambre_chrome::Dialog>
    }
}
